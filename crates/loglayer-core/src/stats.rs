//! 图层统计：按旧 StatsWorker 语义统计各查询图层与搜索的匹配计数及 20 桶分布。
//! 仅服务 `statsFinished` 事件；不改变可见行/搜索匹配结果。

use crate::layers::{LayerSpec, SearchConfig};
use crate::search::LineMatcher;
use crate::source::SourceFile;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub struct LayerStats {
    pub count: u64,
    /// 20 个纵向分桶的匹配密度，按最大桶归一化到 0..=1。
    pub distribution: Vec<f64>,
}

const DEFAULT_LEVELS: [&str; 6] = ["INFO", "WARN", "ERROR", "DEBUG", "TRACE", "FATAL"];

fn bool_config(config: &serde_json::Map<String, Value>, key: &str) -> bool {
    config.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn level_config(config: &serde_json::Map<String, Value>) -> Option<Vec<String>> {
    match config.get("levels") {
        None | Some(Value::Null) => Some(DEFAULT_LEVELS.iter().map(|s| (*s).to_string()).collect()),
        Some(Value::Array(items)) => {
            let levels: Vec<String> = items
                .iter()
                .filter_map(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect();
            (!levels.is_empty()).then_some(levels)
        }
        _ => None,
    }
}

fn stats_matcher_for(layer: &LayerSpec) -> Option<LineMatcher> {
    if layer.kind == "LEVEL" {
        let levels = level_config(&layer.config)?;
        let pattern = format!(
            r"\b(?:{})\b",
            levels
                .iter()
                .map(|level| regex::escape(level))
                .collect::<Vec<_>>()
                .join("|")
        );
        return LineMatcher::compile(&pattern, true, false, false, false).ok();
    }
    let query = layer.config.get("query").and_then(Value::as_str)?;
    if query.is_empty() {
        return None;
    }
    // 与旧 StatsWorker 的查询统计一致：忽略 invert，仅按查询文本本身计数。
    LineMatcher::compile(
        query,
        bool_config(&layer.config, "regex"),
        bool_config(&layer.config, "caseSensitive"),
        bool_config(&layer.config, "wholeWord"),
        false,
    )
    .ok()
}

pub fn compute_layer_stats(
    source: &SourceFile,
    layers: &[LayerSpec],
    search: Option<&SearchConfig>,
) -> BTreeMap<String, LayerStats> {
    struct Task {
        id: String,
        matcher_index: usize,
        parents: Vec<usize>,
    }
    let mut matchers: Vec<LineMatcher> = Vec::new();
    let mut tasks: Vec<Task> = Vec::new();
    let mut active_filters: Vec<usize> = Vec::new();
    for layer in layers {
        if !layer.enabled || layer.id.is_empty() {
            continue;
        }
        let Some(matcher) = stats_matcher_for(layer) else {
            continue;
        };
        let matcher_index = matchers.len();
        matchers.push(matcher);
        let parents = active_filters.clone();
        tasks.push(Task {
            id: layer.id.clone(),
            matcher_index,
            parents,
        });
        // 仅启用的 FILTER/LEVEL 作为后续图层统计的父过滤条件；
        // 渲染层（HIGHLIGHT/ROWTINT）有自身统计但不约束后续图层。
        if matches!(layer.kind.as_str(), "FILTER" | "LEVEL") {
            active_filters.push(matcher_index);
        }
    }
    if let Some(config) = search.filter(|config| !config.query.is_empty()) {
        if let Ok(matcher) = LineMatcher::compile(
            &config.query,
            config.regex,
            config.case_sensitive,
            config.whole_word,
            false,
        ) {
            let matcher_index = matchers.len();
            matchers.push(matcher);
            tasks.push(Task {
                id: "search".to_string(),
                matcher_index,
                parents: Vec::new(),
            });
        }
    }

    let mut counts = vec![0u64; tasks.len()];
    let mut buckets = vec![[0u64; 20]; tasks.len()];
    if !tasks.is_empty() {
        let total_lines = source.line_count().max(1) as u128;
        let mut matched = vec![false; matchers.len()];
        for (line_index, bytes) in source.raw_lines() {
            let text = source.decode_cow(bytes);
            for (index, matcher) in matchers.iter().enumerate() {
                matched[index] = matcher.matches_text(&text);
            }
            let bucket = (((line_index as u128) * 20) / total_lines).min(19) as usize;
            for (task_index, task) in tasks.iter().enumerate() {
                if matched[task.matcher_index]
                    && task.parents.iter().all(|&parent| matched[parent])
                {
                    counts[task_index] += 1;
                    buckets[task_index][bucket] += 1;
                }
            }
        }
    }

    tasks
        .into_iter()
        .enumerate()
        .map(|(index, task)| {
            let max_bucket = buckets[index].iter().copied().max().unwrap_or(0);
            let distribution = if max_bucket == 0 {
                vec![0.0; 20]
            } else {
                buckets[index]
                    .iter()
                    .map(|&bucket| bucket as f64 / max_bucket as f64)
                    .collect()
            };
            (
                task.id,
                LayerStats {
                    count: counts[index],
                    distribution,
                },
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layers::parse_layers;
    use serde_json::json;

    fn source_of(content: &[u8], encoding: &str) -> SourceFile {
        SourceFile::from_memory("stats.log", content.to_vec(), Some(encoding), 1).unwrap()
    }

    #[test]
    fn stats_match_crlf_lines_with_anchored_regex() {
        let src = source_of(b"ERROR alpha\r\nINFO beta\r\nERROR gamma\r\n", "utf-8");
        let layers = parse_layers(&json!([
            {"id":"h1","type":"HIGHLIGHT","name":"alpha","enabled":true,"config":{"query":"ERROR alpha$","regex":true}},
            {"id":"f1","type":"FILTER","name":"gamma","enabled":true,"config":{"query":"ERROR gamma$","regex":true}}
        ]))
        .unwrap();
        let stats = compute_layer_stats(&src, &layers, None);
        assert_eq!(stats.get("h1").unwrap().count, 1);
        assert_eq!(stats.get("f1").unwrap().count, 1);
    }

    #[test]
    fn stats_preserve_line_leading_bom_for_matching() {
        let src = source_of(b"first\n\xef\xbb\xbfERROR alpha\nINFO beta\n", "utf-8");
        let layers = parse_layers(&json!([
            {"id":"h1","type":"HIGHLIGHT","name":"bom","enabled":true,"config":{"query":"^\u{feff}ERROR","regex":true}},
            {"id":"f1","type":"FILTER","name":"bom","enabled":true,"config":{"query":"^\u{feff}ERROR","regex":true}}
        ]))
        .unwrap();
        let stats = compute_layer_stats(&src, &layers, None);
        assert_eq!(stats.get("h1").unwrap().count, 1);
        assert_eq!(stats.get("f1").unwrap().count, 1);
    }

    #[test]
    fn stats_counts_include_parent_filters_and_search_distribution() {
        let src = source_of(
            b"ERROR Database Timeout\nERROR Database\nINFO Database\nERROR Timeout\nERROR Other\n",
            "utf-8",
        );
        let layers = parse_layers(&json!([
            {"id":"l1","type":"FILTER","name":"ERROR","enabled":true,"config":{"query":"ERROR"}},
            {"id":"l2","type":"HIGHLIGHT","name":"Database","enabled":true,"config":{"query":"Database"}},
            {"id":"l3","type":"FILTER","name":"off","enabled":false,"config":{"query":"Critical"}},
            {"id":"l4","type":"ROWTINT","name":"Timeout","enabled":true,"config":{"query":"Timeout"}},
            {"id":"lv","type":"LEVEL","name":"level","enabled":true,"config":{"levels":["INFO"]}}
        ]))
        .unwrap();
        let search = SearchConfig {
            query: "Database".into(),
            regex: false,
            case_sensitive: false,
            whole_word: false,
            mode: "highlight".into(),
            include_hidden: false,
        };
        let stats = compute_layer_stats(&src, &layers, Some(&search));

        let l1 = stats.get("l1").expect("FILTER 统计");
        assert_eq!(l1.count, 4);
        assert_eq!(l1.distribution.len(), 20);
        for (idx, value) in l1.distribution.iter().enumerate() {
            assert_eq!(
                *value,
                if matches!(idx, 0 | 4 | 12 | 16) { 1.0 } else { 0.0 },
                "l1 bucket {idx}"
            );
        }

        let l2 = stats.get("l2").expect("HIGHLIGHT 统计");
        assert_eq!(l2.count, 2, "HIGHLIGHT 应受前置 FILTER 约束");
        assert_eq!(l2.distribution[0], 1.0);
        assert_eq!(l2.distribution[4], 1.0);

        assert!(!stats.contains_key("l3"), "禁用图层不计入统计");
        let l4 = stats.get("l4").expect("ROWTINT 统计");
        assert_eq!(l4.count, 2, "ROWTINT 受前置 FILTER 约束且不作为父条件");
        assert_eq!(l4.distribution[0], 1.0);
        assert_eq!(l4.distribution[12], 1.0);

        let lv = stats.get("lv").expect("LEVEL 统计");
        assert_eq!(lv.count, 0, "LEVEL 统计应同时满足父 FILTER 与等级条件");
        assert_eq!(lv.distribution, vec![0.0; 20]);

        let search_stats = stats.get("search").expect("搜索虚拟图层统计");
        assert_eq!(search_stats.count, 3);
        assert_eq!(search_stats.distribution[0], 1.0);
        assert_eq!(search_stats.distribution[4], 1.0);
        assert_eq!(search_stats.distribution[8], 1.0);
    }

    #[test]
    fn stats_normalize_distribution_and_decode_encoding() {
        let mut content = String::new();
        for i in 0..40 {
            content.push_str(if matches!(i, 0 | 1 | 2 | 39) {
                "ERROR line\n"
            } else {
                "INFO line\n"
            });
        }
        let src = source_of(content.as_bytes(), "utf-8");
        let layers = parse_layers(&json!([
            {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"ERROR"}}
        ]))
        .unwrap();
        let stats = compute_layer_stats(&src, &layers, None);
        let f = stats.get("f").unwrap();
        assert_eq!(f.count, 4);
        assert_eq!(f.distribution[0], 1.0);
        assert_eq!(f.distribution[1], 0.5);
        assert_eq!(f.distribution[19], 0.5);

        let gbk = source_of(
            &[0xB4, 0xED, 0xCE, 0xF3, b' ', b'E', b'R', b'R', b'O', b'R', b' ', 0xD6, 0xD0, b'\n'],
            "gbk",
        );
        let whole = parse_layers(&json!([
            {"id":"w","type":"FILTER","name":"w","enabled":true,"config":{"query":"ERROR","wholeWord":true}}
        ]))
        .unwrap();
        let stats = compute_layer_stats(&gbk, &whole, None);
        assert_eq!(stats.get("w").unwrap().count, 1, "统计必须按源编码解码后匹配");
    }
}
