//! 查询计划结果：位图化可见集/匹配集，支持追加增量合并与取消。

use crate::bitmap::LineBitmap;
use crate::cancel::{CancelToken, ProgressCallback};
use crate::layers::{
    compute_base_visible_bitmap, compute_base_visible_bitmap_with_summaries_and_progress,
    compute_search_matches_from, compute_search_matches_from_with_progress, LayerSpec,
    SearchConfig,
};
use crate::time_index::TimeSummaryMap;
use crate::search::LineMatcher;
use crate::source::{CoreError, SourceFile};
use std::sync::Arc;

pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone)]
pub struct PlanResult {
    pub universe: u64,
    /// 过滤条件基础可见集；None 表示全可见。
    pub base: Option<Arc<LineBitmap>>,
    /// 搜索匹配集（物理行号，与模式无关）。
    pub matches: Arc<LineBitmap>,
    /// 实际显示行集（过滤模式时为 base ∩ matches）；None 表示物理全可见。
    pub visible: Option<Arc<LineBitmap>>,
    pub visible_len: u64,
}

impl PlanResult {
    pub fn all_visible(universe: u64) -> Self {
        Self {
            universe,
            base: None,
            matches: Arc::new(LineBitmap::empty(universe)),
            visible: None,
            visible_len: universe,
        }
    }

    pub fn from_parts(
        universe: u64,
        base: Option<LineBitmap>,
        matches: LineBitmap,
        search: Option<&SearchConfig>,
    ) -> Self {
        let base = base.map(Arc::new);
        let matches = Arc::new(matches);
        let filter_mode = search
            .map(|cfg| cfg.mode == "filter" && !cfg.query.is_empty())
            .unwrap_or(false);
        // 过滤模式：匹配集同步收敛到可见集（base ∩ matches），保证计数/导航与可见行一致，
        // 被过滤层隐藏的搜索命中不得继续占用 rank。
        let (matches, visible) = if filter_mode {
            match &base {
                Some(base_bitmap) => {
                    let visible = Arc::new(base_bitmap.and(&matches));
                    (visible.clone(), Some(visible))
                }
                None => {
                    let visible = Some(matches.clone());
                    (matches, visible)
                }
            }
        } else {
            (matches, base.clone())
        };
        let visible_len = match &visible {
            Some(bitmap) => bitmap.count(),
            None => universe,
        };
        Self {
            universe,
            base,
            matches,
            visible,
            visible_len,
        }
    }

    pub fn byte_size(&self) -> u64 {
        let mut bytes = self.matches.byte_size();
        if let Some(base) = &self.base {
            bytes += base.byte_size();
        }
        if let Some(visible) = &self.visible {
            let same_as_base = self
                .base
                .as_ref()
                .map(|base| Arc::ptr_eq(base, visible))
                .unwrap_or(false);
            let same_as_matches = Arc::ptr_eq(&self.matches, visible);
            if !same_as_base && !same_as_matches {
                bytes += visible.byte_size();
            }
        }
        bytes
    }
}

pub fn compute_plan(
    source: &SourceFile,
    layers: &[LayerSpec],
    search: Option<&SearchConfig>,
    cancel: Option<&CancelToken>,
) -> Result<PlanResult, CoreError> {
    compute_plan_with_summaries(source, layers, search, cancel, None)
}

pub fn compute_plan_with_summaries(
    source: &SourceFile,
    layers: &[LayerSpec],
    search: Option<&SearchConfig>,
    cancel: Option<&CancelToken>,
    time_summaries: Option<&TimeSummaryMap>,
) -> Result<PlanResult, CoreError> {
    compute_plan_with_summaries_and_progress(
        source,
        layers,
        search,
        cancel,
        time_summaries,
        None,
    )
}

pub fn compute_plan_with_summaries_and_progress(
    source: &SourceFile,
    layers: &[LayerSpec],
    search: Option<&SearchConfig>,
    cancel: Option<&CancelToken>,
    time_summaries: Option<&TimeSummaryMap>,
    progress: Option<ProgressCallback<'_>>,
) -> Result<PlanResult, CoreError> {
    if let Some(token) = cancel {
        token.check()?;
    }
    let base_progress = |fraction: f32| {
        if let Some(callback) = progress {
            callback(fraction.clamp(0.0, 1.0) * 0.7);
        }
    };
    let base = compute_base_visible_bitmap_with_summaries_and_progress(
        source,
        layers,
        0,
        cancel,
        time_summaries,
        if progress.is_some() {
            Some(&base_progress)
        } else {
            None
        },
    )?;
    if let Some(token) = cancel {
        token.check()?;
    }
    let match_progress = |fraction: f32| {
        if let Some(callback) = progress {
            callback(0.7 + fraction.clamp(0.0, 1.0) * 0.3);
        }
    };
    let matches = match search {
        Some(cfg) if !cfg.query.is_empty() => compute_search_matches_from_with_progress(
            source,
            cfg,
            0,
            cancel,
            if progress.is_some() {
                Some(&match_progress)
            } else {
                None
            },
        )?,
        _ => LineBitmap::empty(source.line_count()),
    };
    if let Some(token) = cancel {
        token.check()?;
    }
    if let Some(callback) = progress {
        callback(1.0);
    }
    Ok(PlanResult::from_parts(
        source.line_count(),
        base,
        matches,
        search,
    ))
}

/// 追加更新时可直接复用旧结果的条件；相对时间过滤依赖最新时间戳/当前时间，需全量重算。
pub fn can_extend_plan_append(layers: &[LayerSpec]) -> bool {
    !layers
        .iter()
        .any(|layer| layer.enabled && layer.kind == "RELATIVE_TIME_FILTER")
}

/// 在旧计划基础上只扫描追加后缀并与旧结果合并。
/// 前置条件：源版本由同一文件追加而来，layers/search 配置与旧计划一致。
pub fn extend_plan_append(
    old: &PlanResult,
    source: &SourceFile,
    layers: &[LayerSpec],
    search: Option<&SearchConfig>,
    evaluate_from_line: u64,
    cancel: Option<&CancelToken>,
) -> Result<PlanResult, CoreError> {
    let universe = source.line_count();
    if evaluate_from_line >= universe {
        return compute_plan(source, layers, search, cancel);
    }
    if let Some(token) = cancel {
        token.check()?;
    }
    let base = match &old.base {
        None => {
            let suffix = compute_base_visible_bitmap(source, layers, evaluate_from_line, cancel)?;
            if suffix.is_some() {
                return compute_plan(source, layers, search, cancel);
            }
            None
        }
        Some(old_base) => {
            let prefix = old_base.prefix(evaluate_from_line, universe);
            let suffix =
                compute_base_visible_bitmap(source, layers, evaluate_from_line, cancel)?;
            match suffix {
                Some(suffix) => Some(prefix.or(&suffix)),
                None => return compute_plan(source, layers, search, cancel),
            }
        }
    };
    if let Some(token) = cancel {
        token.check()?;
    }
    let matches = match search {
        Some(cfg) if !cfg.query.is_empty() => {
            let prefix = old.matches.prefix(evaluate_from_line, universe);
            let suffix = compute_search_matches_from(source, cfg, evaluate_from_line, cancel)?;
            prefix.or(&suffix)
        }
        _ => LineBitmap::empty(universe),
    };
    if let Some(token) = cancel {
        token.check()?;
    }
    Ok(PlanResult::from_parts(universe, base, matches, search))
}


/// 规范化视图计划：过滤/显示图层与搜索条件的唯一求值入口。
#[derive(Debug, Clone, Default)]
pub struct ViewPlan {
    pub layers: Vec<LayerSpec>,
    pub search: Option<SearchConfig>,
}

impl ViewPlan {
    pub fn new(layers: Vec<LayerSpec>, search: Option<SearchConfig>) -> Self {
        Self { layers, search }
    }

    /// 校验搜索表达式/正则等非法配置，失败返回 CoreError（不执行扫描）。
    pub fn validate(&self) -> Result<(), CoreError> {
        if let Some(search) = &self.search {
            if !search.query.is_empty() {
                LineMatcher::compile(
                    &search.query,
                    search.regex,
                    search.case_sensitive,
                    search.whole_word,
                    false,
                )?;
            }
        }
        for layer in &self.layers {
            if !layer.enabled {
                continue;
            }
            crate::layers::validate_layer(layer)?;
        }
        Ok(())
    }

    /// 稳定的计划键（图层/搜索配置规范化序列化；与源版本组合可作结果缓存键）。
    pub fn plan_key(&self) -> String {
        let layers: Vec<serde_json::Value> = self
            .layers
            .iter()
            .map(|layer| {
                serde_json::json!({
                    "id": layer.id,
                    "type": layer.kind,
                    "enabled": layer.enabled,
                    "config": layer.config,
                })
            })
            .collect();
        let search = self.search.as_ref().map(|cfg| {
            serde_json::json!({
                "query": cfg.query,
                "regex": cfg.regex,
                "caseSensitive": cfg.case_sensitive,
                "wholeWord": cfg.whole_word,
                "mode": cfg.mode,
            })
        });
        serde_json::json!({"layers": layers, "search": search}).to_string()
    }

    pub fn evaluate(
        &self,
        source: &SourceFile,
        cancel: Option<&CancelToken>,
    ) -> Result<PlanResult, CoreError> {
        self.validate()?;
        compute_plan(source, &self.layers, self.search.as_ref(), cancel)
    }

    pub fn evaluate_with_summaries(
        &self,
        source: &SourceFile,
        cancel: Option<&CancelToken>,
        summaries: Option<&TimeSummaryMap>,
    ) -> Result<PlanResult, CoreError> {
        self.validate()?;
        compute_plan_with_summaries(source, &self.layers, self.search.as_ref(), cancel, summaries)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layers::parse_layers;
    use serde_json::json;
    use std::fs::OpenOptions;
    use std::io::Write;

    fn write_source(bytes: &[u8]) -> tempfile::NamedTempFile {
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all(bytes).unwrap();
        f.flush().unwrap();
        f
    }

    #[test]
    fn incremental_append_matches_full_plan() {
        let layers = parse_layers(&json!([
            {"id":"l1","type":"FILTER","name":"f","enabled":true,"config":{"query":"keep","regex":false}},
            {"id":"l2","type":"RANGE","name":"r","enabled":true,"config":{"start":1,"end":100000}}
        ]))
        .unwrap();
        let search = SearchConfig {
            query: "needle".into(),
            regex: false,
            case_sensitive: false,
            whole_word: false,
            mode: "highlight".into(),
            include_hidden: false,
        };
        let initial = "keep needle 1\nother\nkeep 3\nkeep needle 4\n";
        let f = write_source(initial.as_bytes());
        let old_source = SourceFile::open(f.path(), f.path(), false, None, 1).unwrap();
        let old_plan = compute_plan(&old_source, &layers, Some(&search), None).unwrap();

        // 追加不改写旧最后一行（旧文件以换行结尾）
        let suffix = "keep needle 5\nother 6\nkeep 7\nkeep needle 8\n";
        let mut handle = OpenOptions::new().append(true).open(f.path()).unwrap();
        handle.write_all(suffix.as_bytes()).unwrap();
        handle.flush().unwrap();
        let (new_source, touched) = SourceFile::open_incremental(&old_source, None, 2).unwrap();
        assert!(!touched);
        let extended = extend_plan_append(
            &old_plan,
            &new_source,
            &layers,
            Some(&search),
            old_source.line_count(),
            None,
        )
        .unwrap();
        let full = compute_plan(&new_source, &layers, Some(&search), None).unwrap();
        assert_eq!(extended.visible_len, full.visible_len);
        assert_eq!(
            extended.matches.to_vec(),
            full.matches.to_vec()
        );
        assert_eq!(
            extended.visible.as_ref().map(|v| v.to_vec()),
            full.visible.as_ref().map(|v| v.to_vec())
        );
    }

    #[test]
    fn filter_mode_matches_exclude_layer_hidden_hits() {
        // 旧 Python `_apply_search_filter`：切换过滤模式时 search_matches 同步收敛到可见集，
        // 被 FILTER 图层隐藏的匹配不得计入匹配计数/导航。
        let content = "ERROR alpha\nINFO beta\nERROR gamma\nINFO delta\nERROR epsilon\nINFO zeta\n";
        let file = write_source(content.as_bytes());
        let src = SourceFile::open(file.path(), file.path(), false, None, 1).unwrap();
        let layers = parse_layers(&json!([
            {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"ERROR","regex":false}}
        ]))
        .unwrap();
        let search = SearchConfig {
            query: "INFO".into(),
            regex: false,
            case_sensitive: false,
            whole_word: false,
            mode: "filter".into(),
            include_hidden: false,
        };
        let plan = compute_plan(&src, &layers, Some(&search), None).unwrap();
        assert_eq!(plan.visible_len, 0, "过滤模式可见集应为空");
        assert_eq!(
            plan.matches.to_vec(),
            Vec::<u64>::new(),
            "过滤模式下被图层隐藏的搜索匹配不得保留在 matches 中"
        );

        let search_visible = SearchConfig {
            query: "alpha".into(),
            ..search.clone()
        };
        let plan_visible = compute_plan(&src, &layers, Some(&search_visible), None).unwrap();
        assert_eq!(plan_visible.visible.as_ref().unwrap().to_vec(), vec![0]);
        assert_eq!(plan_visible.matches.to_vec(), vec![0]);

        let highlight = SearchConfig {
            query: "INFO".into(),
            mode: "highlight".into(),
            ..search
        };
        let plan_highlight = compute_plan(&src, &layers, Some(&highlight), None).unwrap();
        assert_eq!(
            plan_highlight.matches.to_vec(),
            vec![1, 3, 5],
            "高亮模式保持全文件原始匹配集"
        );
        assert_eq!(plan_highlight.visible.as_ref().unwrap().to_vec(), vec![0, 2, 4]);
    }

    #[test]
    fn incremental_append_retouched_last_line_and_filter_mode() {
        let layers = parse_layers(&json!([
            {"id":"l1","type":"FILTER","name":"f","enabled":true,"config":{"query":"alpha","regex":false}}
        ]))
        .unwrap();
        let search = SearchConfig {
            query: "hit".into(),
            regex: false,
            case_sensitive: false,
            whole_word: false,
            mode: "filter".into(),
            include_hidden: false,
        };
        let f = write_source(b"alpha hit\nalpha no\nbeta");
        let old_source = SourceFile::open(f.path(), f.path(), false, None, 1).unwrap();
        let old_plan = compute_plan(&old_source, &layers, Some(&search), None).unwrap();
        assert_eq!(old_plan.visible_len, 1);
        let mut handle = OpenOptions::new().append(true).open(f.path()).unwrap();
        handle.write_all(b" hit\nalpha hit\n").unwrap();
        handle.flush().unwrap();
        let (new_source, touched) = SourceFile::open_incremental(&old_source, None, 2).unwrap();
        assert!(touched);
        let evaluate_from = old_source.line_count() - 1;
        let extended = extend_plan_append(
            &old_plan,
            &new_source,
            &layers,
            Some(&search),
            evaluate_from,
            None,
        )
        .unwrap();
        let full = compute_plan(&new_source, &layers, Some(&search), None).unwrap();
        assert_eq!(extended.visible_len, full.visible_len);
        assert_eq!(extended.matches.to_vec(), full.matches.to_vec());
        assert_eq!(
            extended.visible.as_ref().map(|v| v.to_vec()),
            full.visible.as_ref().map(|v| v.to_vec())
        );
        assert_eq!(
            extended.visible.as_ref().unwrap().to_vec(),
            vec![0, 3]
        );
    }


    #[test]
    fn time_summary_plan_matches_full_scan_across_ranges() {
        use crate::time_index::{build_chunk_time_summaries, TimeSummaryMap};
        use chrono::{Duration, NaiveDate};
        use std::io::Write;
        let base = NaiveDate::from_ymd_opt(2024, 3, 7)
            .unwrap()
            .and_hms_opt(0, 0, 0)
            .unwrap();
        let mut content = String::new();
        for i in 0..30000i64 {
            if i % 13 == 0 {
                content.push_str(&format!("missing timestamp line {i}\n"));
            } else {
                let ts = base + Duration::seconds((i * 7919) % 600000);
                content.push_str(&format!(
                    "{} INFO entry {i}\n",
                    ts.format("%Y-%m-%d %H:%M:%S")
                ));
            }
        }
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all(content.as_bytes()).unwrap();
        f.flush().unwrap();
        let source = SourceFile::open(f.path(), f.path(), false, None, 1).unwrap();
        let summaries = build_chunk_time_summaries(&source, "auto", None).unwrap();
        let mut map = TimeSummaryMap::new();
        map.insert("auto".into(), Arc::new(summaries));

        let cases = [
            ("2024-03-07 01:00:00", "2024-03-07 01:00:40", true),
            ("2024-03-08 12:00:00", "2024-03-09 12:00:00", true),
            ("2024-03-12 00:00:00", "", true),
            ("", "2024-03-07 00:10:00", true),
            ("2024-03-08 12:00:00", "2024-03-09 12:00:00", false),
        ];
        for (start, end, exclude) in cases {
            let layers = parse_layers(&json!([
                {
                    "id": "t",
                    "type": "TIME_RANGE_FILTER",
                    "name": "time",
                    "enabled": true,
                    "config": {
                        "start_time": start,
                        "end_time": end,
                        "time_format": "auto",
                        "exclude_outside_range": exclude
                    }
                }
            ]))
            .unwrap();
            let expected = compute_plan(&source, &layers, None, None).unwrap();
            let got =
                compute_plan_with_summaries(&source, &layers, None, None, Some(&map)).unwrap();
            assert_eq!(got.visible_len, expected.visible_len, "case={start}..{end} exclude={exclude}");
            assert_eq!(
                got.visible.as_ref().map(|v| v.to_vec()),
                expected.visible.as_ref().map(|v| v.to_vec()),
                "case={start}..{end} exclude={exclude}"
            );
            assert_eq!(
                got.visible.as_ref().map(|v| v.to_vec()),
                expected.visible.as_ref().map(|v| v.to_vec())
            );
        }
    }

    #[test]
    fn relative_time_requires_full_recompute() {
        let layers = parse_layers(&json!([
            {"id":"l1","type":"RELATIVE_TIME_FILTER","name":"r","enabled":true,"config":{"value":"5","unit":"minutes","anchor":"latest"}}
        ]))
        .unwrap();
        assert!(!can_extend_plan_append(&layers));
        let layers2 = parse_layers(&json!([
            {"id":"l1","type":"FILTER","name":"f","enabled":true,"config":{"query":"x"}}
        ]))
        .unwrap();
        assert!(can_extend_plan_append(&layers2));
    }

    #[test]
    fn cancelled_plan_does_not_publish_result() {
        let f = write_source(b"alpha\nbeta\ngamma\n");
        let source = SourceFile::open(f.path(), f.path(), false, None, 1).unwrap();
        let layers = parse_layers(&json!([
            {"id":"l1","type":"FILTER","name":"f","enabled":true,"config":{"query":"alpha"}}
        ]))
        .unwrap();
        let token = CancelToken::new();
        token.cancel();
        let err = compute_plan(&source, &layers, None, Some(&token)).unwrap_err();
        assert!(matches!(err, CoreError::Cancelled));
    }
}


#[cfg(test)]
mod view_plan_tests {
    use super::*;
    use crate::layers::parse_layers;
    use serde_json::json;

    fn source() -> SourceFile {
        SourceFile::from_memory(
            "v.log",
            b"2026-01-01 INFO alpha\n2026-01-01 ERROR beta\n2026-01-02 ERROR gamma\n".to_vec(),
            None,
            1,
        )
        .unwrap()
    }

    #[test]
    fn view_plan_validates_normalizes_key_and_evaluates_and_conditions() {
        let layers = parse_layers(&json!([
            {"id": "f", "type": "FILTER", "name": "f", "enabled": true, "config": {"query": "ERROR"}}
        ]))
        .unwrap();
        let search_cfg = SearchConfig {
            query: "gamma".into(),
            regex: false,
            case_sensitive: true,
            whole_word: false,
            mode: "highlight".into(),
            include_hidden: false,
        };
        let plan = ViewPlan::new(layers.clone(), Some(search_cfg.clone()));
        let same = ViewPlan::new(layers.clone(), Some(search_cfg.clone()));
        assert_eq!(plan.plan_key(), same.plan_key());
        let different_search = ViewPlan::new(
            layers.clone(),
            Some(SearchConfig {
                query: "beta".into(),
                ..search_cfg
            }),
        );
        assert_ne!(plan.plan_key(), different_search.plan_key());
        plan.validate().unwrap();
        let result = plan.evaluate(&source(), None).unwrap();
        assert_eq!(result.visible_len, 2);
        assert_eq!(result.matches.count(), 1);

        let bad_search = ViewPlan::new(
            layers.clone(),
            Some(SearchConfig {
                query: "(".into(),
                regex: true,
                ..Default::default()
            }),
        );
        assert!(bad_search.validate().is_err());
        assert!(bad_search.evaluate(&source(), None).is_err());
        let bad_layer = ViewPlan::new(
            parse_layers(&json!([
                {"id": "f", "type": "FILTER", "name": "f", "enabled": true, "config": {"query": "(", "regex": true}}
            ]))
            .unwrap(),
            None,
        );
        assert!(bad_layer.evaluate(&source(), None).is_err());
    }
}
