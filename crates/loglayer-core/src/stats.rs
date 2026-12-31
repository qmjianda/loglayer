//! 图层统计：按旧 StatsWorker 语义统计各查询图层与搜索的匹配计数及 20 桶分布。
//! 仅服务 `statsFinished` 事件；不改变可见行/搜索匹配结果。

use crate::cancel::CancelToken;
use crate::layers::{LayerSpec, SearchConfig};
use crate::search::LineMatcher;
use crate::source::{CoreError, SourceFile};
use serde_json::Value;
use std::collections::BTreeMap;
use rayon::prelude::*;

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

#[derive(Clone, Debug, PartialEq, Eq)]
enum StatsMatcherInput {
    Levels(Vec<String>),
    Query {
        query: String,
        regex: bool,
        case_sensitive: bool,
        whole_word: bool,
    },
}

fn stats_matcher_input(layer: &LayerSpec) -> Option<StatsMatcherInput> {
    if layer.kind == "LEVEL" {
        return level_config(&layer.config).map(StatsMatcherInput::Levels);
    }
    let query = layer.config.get("query").and_then(Value::as_str)?;
    if query.is_empty() {
        return None;
    }
    // 与旧 StatsWorker 的查询统计一致：忽略 invert，仅按查询文本本身计数。
    Some(StatsMatcherInput::Query {
        query: query.to_string(),
        regex: bool_config(&layer.config, "regex"),
        case_sensitive: bool_config(&layer.config, "caseSensitive"),
        whole_word: bool_config(&layer.config, "wholeWord"),
    })
}

fn compile_query_matcher(
    query: &str,
    regex: bool,
    case_sensitive: bool,
    whole_word: bool,
) -> Option<LineMatcher> {
    LineMatcher::compile(query, regex, case_sensitive, whole_word, false).ok()
}

fn compile_stats_matcher(input: &StatsMatcherInput) -> Option<LineMatcher> {
    match input {
        StatsMatcherInput::Levels(levels) => {
            let pattern = format!(
                r"\b(?:{})\b",
                levels
                    .iter()
                    .map(|level| regex::escape(level))
                    .collect::<Vec<_>>()
                    .join("|")
            );
            LineMatcher::compile(&pattern, true, false, false, false).ok()
        }
        StatsMatcherInput::Query {
            query,
            regex,
            case_sensitive,
            whole_word,
        } => compile_query_matcher(query, *regex, *case_sensitive, *whole_word),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct StatsSearchInput {
    query: String,
    regex: bool,
    case_sensitive: bool,
    whole_word: bool,
}

fn stats_search_input(search: Option<&SearchConfig>) -> Option<StatsSearchInput> {
    let config = search.filter(|config| !config.query.is_empty())?;
    Some(StatsSearchInput {
        query: config.query.clone(),
        regex: config.regex,
        case_sensitive: config.case_sensitive,
        whole_word: config.whole_word,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct StatsSourceKey {
    generation: u64,
    size: u64,
    line_count: u64,
    encoding: String,
    cutoff_bytes: Option<u64>,
    content_fingerprint: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct StatsLayerKey {
    id: String,
    kind: String,
    matcher: StatsMatcherInput,
    is_parent_filter: bool,
}

/// 统计输入键：结构化字段精确比较，避免分隔符拼接或哈希碰撞。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatsInputKey {
    source: StatsSourceKey,
    layers: Vec<StatsLayerKey>,
    search: Option<StatsSearchInput>,
}

/// 统计输入键与 `compute_layer_stats_with_cancel` 共享同一归一化 helper；
/// 仅包含统计实际读取的源身份/有效任务/搜索输入，排除视觉-only 字段。
pub fn stats_input_key(
    source: &SourceFile,
    layers: &[LayerSpec],
    search: Option<&SearchConfig>,
) -> StatsInputKey {
    let source_key = StatsSourceKey {
        generation: source.generation,
        size: source.size,
        line_count: source.line_count(),
        encoding: source.encoding.clone(),
        cutoff_bytes: source.cutoff_bytes,
        content_fingerprint: source.content_fingerprint().to_string(),
    };
    let mut layer_keys = Vec::new();
    for layer in layers {
        if !layer.enabled || layer.id.is_empty() {
            continue;
        }
        let Some(matcher) = stats_matcher_input(layer) else {
            continue;
        };
        layer_keys.push(StatsLayerKey {
            id: layer.id.clone(),
            kind: layer.kind.clone(),
            matcher,
            is_parent_filter: matches!(layer.kind.as_str(), "FILTER" | "LEVEL"),
        });
    }
    StatsInputKey {
        source: source_key,
        layers: layer_keys,
        search: stats_search_input(search),
    }
}

pub fn compute_layer_stats(
    source: &SourceFile,
    layers: &[LayerSpec],
    search: Option<&SearchConfig>,
) -> BTreeMap<String, LayerStats> {
    compute_layer_stats_with_cancel(source, layers, search, None)
        .expect("compute_layer_stats without cancel token cannot fail")
}

/// 可取消的图层统计入口：稀疏块并行扫描并按块归并整数计数/20 桶。
pub fn compute_layer_stats_with_cancel(
    source: &SourceFile,
    layers: &[LayerSpec],
    search: Option<&SearchConfig>,
    cancel: Option<&CancelToken>,
) -> Result<BTreeMap<String, LayerStats>, CoreError> {
    struct Task {
        id: String,
        matcher_index: usize,
        parents: Vec<usize>,
    }
    const BUCKETS: usize = 20;
    const CHECK_INTERVAL_LINES: usize = 1024;
    let mut matchers: Vec<LineMatcher> = Vec::new();
    let mut tasks: Vec<Task> = Vec::new();
    let mut active_filters: Vec<usize> = Vec::new();
    for layer in layers {
        if !layer.enabled || layer.id.is_empty() {
            continue;
        }
        let Some(input) = stats_matcher_input(layer) else {
            continue;
        };
        let Some(matcher) = compile_stats_matcher(&input) else {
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
    if let Some(input) = stats_search_input(search) {
        if let Some(matcher) =
            compile_query_matcher(&input.query, input.regex, input.case_sensitive, input.whole_word)
        {
            let matcher_index = matchers.len();
            matchers.push(matcher);
            tasks.push(Task {
                id: "search".to_string(),
                matcher_index,
                parents: Vec::new(),
            });
        }
    }

    // 无有效任务时直接返回空结果，不安装/进入并行线程池。
    if tasks.is_empty() {
        return Ok(BTreeMap::new());
    }
    if let Some(token) = cancel {
        token.check()?;
    }

    let total_lines = source.line_count().max(1) as u128;
    let ranges = source.chunk_ranges_from(0);
    let lb = source.index.line_break;
    let stride = tasks.len() * (1 + BUCKETS);
    let accumulated = if ranges.is_empty() {
        vec![0u64; stride]
    } else {
        #[cfg(test)]
        test_hook::on_install(&source.path);
        crate::parallel::install(|| {
            ranges
                .par_iter()
                .enumerate()
                .try_fold(
                    || vec![0u64; stride],
                    |mut acc, (chunk_index, range)| -> Result<Vec<u64>, CoreError> {
                        if let Some(token) = cancel {
                            token.check()?;
                        }
                        #[cfg(test)]
                        test_hook::on_chunk(&source.path, chunk_index as u64);
                        #[cfg(not(test))]
                        let _ = chunk_index;
                        let mut matched = vec![false; matchers.len()];
                        let mut check_countdown = CHECK_INTERVAL_LINES;
                        for (line_index, bytes) in
                            SourceFile::chunk_iter(range.bytes, range.line_start, lb)
                        {
                            if let Some(token) = cancel {
                                if check_countdown == 0 {
                                    token.check()?;
                                    check_countdown = CHECK_INTERVAL_LINES;
                                }
                                check_countdown -= 1;
                            }
                            #[cfg(test)]
                            test_hook::on_line(&source.path, line_index);
                            let text = source.decode_cow(bytes);
                            for (index, matcher) in matchers.iter().enumerate() {
                                matched[index] = matcher.matches_text(&text);
                            }
                            let bucket = (((line_index as u128) * 20) / total_lines).min(19) as usize;
                            for (task_index, task) in tasks.iter().enumerate() {
                                if matched[task.matcher_index]
                                    && task.parents.iter().all(|&parent| matched[parent])
                                {
                                    let base = task_index * (1 + BUCKETS);
                                    acc[base] += 1;
                                    acc[base + 1 + bucket] += 1;
                                }
                            }
                        }
                        Ok(acc)
                    },
                )
                .try_reduce(
                    || vec![0u64; stride],
                    |mut left, right| -> Result<Vec<u64>, CoreError> {
                        for (target, value) in left.iter_mut().zip(right.iter()) {
                            *target += *value;
                        }
                        Ok(left)
                    },
                )
        })?
    };
    if let Some(token) = cancel {
        token.check()?;
    }

    Ok(tasks
        .into_iter()
        .enumerate()
        .map(|(index, task)| {
            let base = index * (1 + BUCKETS);
            let count = accumulated[base];
            let max_bucket = accumulated[base + 1..base + 1 + BUCKETS]
                .iter()
                .copied()
                .max()
                .unwrap_or(0);
            let distribution = if max_bucket == 0 {
                vec![0.0; 20]
            } else {
                accumulated[base + 1..base + 1 + BUCKETS]
                    .iter()
                    .map(|&bucket| bucket as f64 / max_bucket as f64)
                    .collect()
            };
            (task.id, LayerStats { count, distribution })
        })
        .collect())
}

#[cfg(test)]
mod test_hook {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{mpsc, Arc, Condvar, Mutex, MutexGuard};
    use std::time::Duration;

    static TEST_GUARD: Mutex<()> = Mutex::new(());
    static ACTIVE_PATH: Mutex<Option<PathBuf>> = Mutex::new(None);
    static LINES: AtomicU64 = AtomicU64::new(0);
    static CHUNKS: AtomicU64 = AtomicU64::new(0);
    static INSTALLS: AtomicU64 = AtomicU64::new(0);
    static PAUSE_LINE: AtomicU64 = AtomicU64::new(u64::MAX);
    static PAUSE_CHUNK: AtomicU64 = AtomicU64::new(u64::MAX);
    static PAUSED: AtomicBool = AtomicBool::new(false);
    static REACHED_TX: Mutex<Option<mpsc::Sender<()>>> = Mutex::new(None);
    static REACHED_RX: Mutex<Option<mpsc::Receiver<()>>> = Mutex::new(None);
    static RELEASE_GATE: Mutex<Option<Arc<(Mutex<bool>, Condvar)>>> = Mutex::new(None);

    pub struct HookGuard {
        _guard: MutexGuard<'static, ()>,
        release_gate: Arc<(Mutex<bool>, Condvar)>,
    }

    impl HookGuard {
        pub fn wait_reached(&self) {
            let rx = REACHED_RX
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .take()
                .expect("测试钩子通道不存在");
            rx.recv_timeout(Duration::from_secs(5))
                .expect("等待统计扫描到达测试钩子超时");
        }

        pub fn release(&self) {
            let (lock, condvar) = &*self.release_gate;
            let mut released = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            *released = true;
            condvar.notify_all();
        }
    }

    impl Drop for HookGuard {
        fn drop(&mut self) {
            self.release();
            *ACTIVE_PATH
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
            *REACHED_TX
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
            *REACHED_RX
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
            *RELEASE_GATE
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
            PAUSE_LINE.store(u64::MAX, Ordering::SeqCst);
            PAUSE_CHUNK.store(u64::MAX, Ordering::SeqCst);
            PAUSED.store(false, Ordering::SeqCst);
            LINES.store(0, Ordering::SeqCst);
            CHUNKS.store(0, Ordering::SeqCst);
            INSTALLS.store(0, Ordering::SeqCst);
        }
    }

    pub fn begin(path: &str, pause_line: Option<u64>, pause_chunk: Option<u64>) -> HookGuard {
        let guard = TEST_GUARD
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *ACTIVE_PATH
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(PathBuf::from(path));
        LINES.store(0, Ordering::SeqCst);
        CHUNKS.store(0, Ordering::SeqCst);
        INSTALLS.store(0, Ordering::SeqCst);
        PAUSE_LINE.store(pause_line.unwrap_or(u64::MAX), Ordering::SeqCst);
        PAUSE_CHUNK.store(pause_chunk.unwrap_or(u64::MAX), Ordering::SeqCst);
        PAUSED.store(false, Ordering::SeqCst);
        let (tx, rx) = mpsc::channel();
        *REACHED_TX
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(tx);
        *REACHED_RX
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(rx);
        let release_gate = Arc::new((Mutex::new(false), Condvar::new()));
        *RELEASE_GATE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(release_gate.clone());
        HookGuard {
            _guard: guard,
            release_gate,
        }
    }

    fn is_active(path: &Path) -> bool {
        ACTIVE_PATH
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_deref()
            == Some(path)
    }

    fn pause_now() {
        if let Some(tx) = REACHED_TX
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_ref()
        {
            let _ = tx.send(());
        }
        let gate = RELEASE_GATE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        if let Some(gate) = gate {
            let (lock, condvar) = &*gate;
            let mut released = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            while !*released {
                let (next, timeout) = condvar
                    .wait_timeout(released, Duration::from_secs(10))
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                released = next;
                if timeout.timed_out() {
                    break;
                }
            }
        }
    }

    pub fn on_install(path: &Path) {
        if is_active(path) {
            INSTALLS.fetch_add(1, Ordering::SeqCst);
        }
    }

    pub fn on_chunk(path: &Path, chunk_index: u64) {
        if !is_active(path) {
            return;
        }
        CHUNKS.fetch_add(1, Ordering::SeqCst);
        if PAUSE_CHUNK.load(Ordering::SeqCst) == chunk_index
            && !PAUSED.swap(true, Ordering::SeqCst)
        {
            pause_now();
        }
    }

    pub fn on_line(path: &Path, line: u64) {
        if !is_active(path) {
            return;
        }
        LINES.fetch_add(1, Ordering::SeqCst);
        if PAUSE_LINE.load(Ordering::SeqCst) == line && !PAUSED.swap(true, Ordering::SeqCst) {
            pause_now();
        }
    }

    pub fn lines_scanned() -> u64 {
        LINES.load(Ordering::SeqCst)
    }

    pub fn install_calls() -> u64 {
        INSTALLS.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cancel::CancelToken;
    use crate::layers::parse_layers;
    use crate::source::CoreError;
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

    fn named_source(name: &str, content: &[u8], encoding: &str) -> SourceFile {
        SourceFile::from_memory(name, content.to_vec(), Some(encoding), 1).unwrap()
    }

    fn parity_layers() -> Vec<LayerSpec> {
        parse_layers(&json!([
            {"id":"f1","type":"FILTER","name":"ERROR","enabled":true,"config":{"query":"ERROR"}},
            {"id":"lv","type":"LEVEL","name":"level","enabled":true,"config":{"levels":["ERROR","INFO"]}},
            {"id":"h1","type":"HIGHLIGHT","name":"Database","enabled":true,"config":{"query":"Database"}},
            {"id":"rt","type":"ROWTINT","name":"Timeout","enabled":true,"config":{"query":"Timeout"}},
            {"id":"off","type":"FILTER","name":"off","enabled":false,"config":{"query":"ERROR"}},
            {"id":"bad","type":"FILTER","name":"bad","enabled":true,"config":{"query":"[","regex":true}}
        ]))
        .unwrap()
    }

    fn parity_search() -> SearchConfig {
        SearchConfig {
            query: "Database".into(),
            regex: false,
            case_sensitive: false,
            whole_word: false,
            mode: "highlight".into(),
            include_hidden: false,
        }
    }

    #[test]
    fn stats_parallel_matches_serial_across_encodings_and_boundaries() {
        let layers = parity_layers();
        let search = parity_search();
        let mut utf8 = String::new();
        for i in 0..3000 {
            utf8.push_str(if i % 3 == 0 {
                "ERROR Database Timeout 日志\r\n"
            } else if i % 3 == 1 {
                "INFO Database\r\n"
            } else {
                "WARN other\r\n"
            });
        }
        utf8.push_str("ERROR 末尾无换行");
        let mut bom = Vec::from(&b"\xef\xbb\xbf"[..]);
        for i in 0..500 {
            bom.extend_from_slice(format!("ERROR Database {i}\n").as_bytes());
        }
        bom.extend_from_slice("\u{feff}ERROR Database\n".as_bytes());
        let gbk = vec![
            0xB4, 0xED, 0xCE, 0xF3, b' ', b'E', b'R', b'R', b'O', b'R', b' ',
            0xB6, 0xAB, 0xBF, 0xD5, b'\n', b'I', b'N', b'F', b'O', b'\n',
        ];
        let mut utf16le = vec![0xFF, 0xFE];
        for i in 0..600 {
            for unit in format!("ERROR Database line {i}\n").encode_utf16() {
                utf16le.extend_from_slice(&unit.to_le_bytes());
            }
        }
        let mut long_line = Vec::new();
        for i in 0..20 {
            long_line.extend_from_slice(format!("ERROR Database short {i}\n").as_bytes());
        }
        long_line.extend(std::iter::repeat(b'x').take(1_100_000));
        long_line.extend_from_slice(b"\nERROR Database tail");
        let fixtures = vec![
            ("stats-parity-utf8.log", utf8.into_bytes(), "utf-8"),
            ("stats-parity-bom.log", bom, "utf-8"),
            ("stats-parity-gbk.log", gbk, "gbk"),
            ("stats-parity-u16.log", utf16le, "utf-16le"),
            ("stats-parity-long.log", long_line, "utf-8"),
            ("stats-parity-empty.log", Vec::new(), "utf-8"),
            ("stats-parity-bom-only.log", vec![0xEF, 0xBB, 0xBF], "utf-8"),
        ];
        for (name, bytes, encoding) in fixtures {
            let src = SourceFile::from_memory(name, bytes, Some(encoding), 1).unwrap();
            crate::parallel::configure_worker_limit(1).unwrap();
            let serial = compute_layer_stats(&src, &layers, Some(&search));
            crate::parallel::configure_worker_limit(4).unwrap();
            let parallel = compute_layer_stats(&src, &layers, Some(&search));
            assert_eq!(parallel, serial, "并行/串行统计结果必须逐字段一致: {name}");
        }
        crate::parallel::configure_worker_limit(4).unwrap();
    }

    #[test]
    fn stats_concurrent_requests_isolated_and_worker_switch_safe() {
        crate::parallel::configure_worker_limit(4).unwrap();
        let mut content = String::new();
        for i in 0..3000 {
            content.push_str(if i % 2 == 0 {
                "ERROR Database\n"
            } else {
                "INFO line\n"
            });
        }
        let src = named_source("stats-concurrent.log", content.as_bytes(), "utf-8");
        let layers_error = parse_layers(&json!([
            {"id":"err","type":"HIGHLIGHT","name":"err","enabled":true,"config":{"query":"ERROR"}}
        ]))
        .unwrap();
        let layers_info = parse_layers(&json!([
            {"id":"info","type":"FILTER","name":"info","enabled":true,"config":{"query":"INFO"}}
        ]))
        .unwrap();
        let expected_error = compute_layer_stats(&src, &layers_error, None);
        let expected_info = compute_layer_stats(&src, &layers_info, None);
        let (a, b) = std::thread::scope(|scope| {
            let h1 = scope.spawn(|| compute_layer_stats(&src, &layers_error, None));
            let h2 = scope.spawn(|| compute_layer_stats(&src, &layers_info, None));
            crate::parallel::configure_worker_limit(16).unwrap();
            (h1.join().unwrap(), h2.join().unwrap())
        });
        assert_eq!(a, expected_error);
        assert_eq!(b, expected_info);
        assert_eq!(a.len(), 1);
        assert_eq!(b.len(), 1);
        crate::parallel::configure_worker_limit(4).unwrap();
    }

    #[test]
    fn stats_parallel_matches_serial_bucket_boundaries_and_duplicate_ids() {
        let mut lines = Vec::new();
        for i in 0..40 {
            lines.push(if matches!(i, 0 | 1 | 2 | 19 | 20 | 39) {
                "ERROR Database\n".to_string()
            } else {
                "INFO Database\n".to_string()
            });
        }
        let content = lines.join("");
        let src = named_source("stats-parity-bucket.log", content.as_bytes(), "utf-8");
        let layers = parse_layers(&json!([
            {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"ERROR"}},
            {"id":"dup","type":"HIGHLIGHT","name":"first","enabled":true,"config":{"query":"ERROR"}},
            {"id":"dup","type":"HIGHLIGHT","name":"second","enabled":true,"config":{"query":"Database"}},
            {"id":"","type":"FILTER","name":"empty-id","enabled":true,"config":{"query":"ERROR"}},
            {"id":"empty","type":"FILTER","name":"empty-query","enabled":true,"config":{"query":""}},
            {"id":"disabled","type":"FILTER","name":"disabled","enabled":false,"config":{"query":"ERROR"}},
            {"id":"invalid","type":"FILTER","name":"invalid","enabled":true,"config":{"query":"[","regex":true}}
        ]))
        .unwrap();
        let search = parity_search();
        crate::parallel::configure_worker_limit(1).unwrap();
        let serial = compute_layer_stats(&src, &layers, Some(&search));
        crate::parallel::configure_worker_limit(4).unwrap();
        let parallel = compute_layer_stats(&src, &layers, Some(&search));
        assert_eq!(parallel, serial);
        assert_eq!(serial.get("f").unwrap().count, 6);
        assert_eq!(serial.get("f").unwrap().distribution.len(), 20);
        assert!(serial.contains_key("dup"));
        assert!(!serial.contains_key("empty-id"));
        assert!(!serial.contains_key("empty"));
        assert!(!serial.contains_key("disabled"));
        assert!(!serial.contains_key("invalid"));
        assert_eq!(serial.get("search").unwrap().count, 40);

        // 独立按公式核对 20 桶边界。
        let total = src.line_count() as u128;
        let mut expected = [0u64; 20];
        for i in 0..40u64 {
            if matches!(i, 0 | 1 | 2 | 19 | 20 | 39) {
                let bucket = (((i as u128) * 20) / total.max(1)).min(19) as usize;
                expected[bucket] += 1;
            }
        }
        let max = expected.iter().copied().max().unwrap();
        let expected_dist: Vec<f64> = expected
            .iter()
            .map(|&b| b as f64 / max as f64)
            .collect();
        assert_eq!(serial["f"].distribution, expected_dist);
        let no_match = parse_layers(&json!([
            {"id":"none","type":"HIGHLIGHT","name":"none","enabled":true,"config":{"query":"ZZZ_NO_MATCH"}}
        ]))
        .unwrap();
        let empty_stats = SourceFile::from_memory("stats-empty.log", Vec::new(), Some("utf-8"), 1).unwrap();
        let res = compute_layer_stats(&empty_stats, &no_match, None);
        assert_eq!(res["none"].count, 0);
        assert_eq!(res["none"].distribution, vec![0.0; 20]);
        crate::parallel::configure_worker_limit(4).unwrap();
    }

    #[test]
    fn stats_chunk_iter_matches_raw_lines_line_numbers_and_bytes() {
        let mut crlf = Vec::new();
        for i in 0..42000 {
            crlf.extend_from_slice(format!("line {i} ERROR\r\n").as_bytes());
        }
        crlf.extend_from_slice(b"last no newline");
        let mut bom = Vec::from(&b"\xef\xbb\xbf"[..]);
        for i in 0..42000 {
            bom.extend_from_slice(format!("bom line {i}\n").as_bytes());
        }
        let mut long = Vec::new();
        for i in 0..10 {
            long.extend_from_slice(format!("short {i}\n").as_bytes());
        }
        long.extend(std::iter::repeat(b'a').take(1_100_000));
        long.extend_from_slice(b"\nTAIL\n");
        let mut utf16le = vec![0xFF, 0xFE];
        for i in 0..58000 {
            for unit in format!("u16 line {i} ERROR\n").encode_utf16() {
                utf16le.extend_from_slice(&unit.to_le_bytes());
            }
        }
        let mut gbk = Vec::new();
        for i in 0..42000 {
            gbk.extend_from_slice(format!("gbk {i} ERROR\n").as_bytes());
        }
        let fixtures = vec![
            ("empty", Vec::new(), "utf-8"),
            ("bom_only", vec![0xEF, 0xBB, 0xBF], "utf-8"),
            ("crlf", crlf, "utf-8"),
            ("bom", bom, "utf-8"),
            ("long", long, "utf-8"),
            ("utf16le", utf16le, "utf-16-le"),
            ("gbk", gbk, "gbk"),
        ];
        for (name, bytes, encoding) in fixtures {
            let src = SourceFile::from_memory(name, bytes, Some(encoding), 1).unwrap();
            let raw: Vec<(u64, Vec<u8>)> = src
                .raw_lines()
                .map(|(idx, line)| (idx, line.to_vec()))
                .collect();
            let ranges = src.chunk_ranges_from(0);
            let mut from_chunks: Vec<(u64, Vec<u8>)> = Vec::new();
            let mut expect_line = 0u64;
            for range in &ranges {
                assert_eq!(range.line_start, expect_line, "{name} 块起始行号必须连续");
                assert!(range.line_end > range.line_start, "{name} 块不能为空");
                let mut count = 0u64;
                for (idx, line) in SourceFile::chunk_iter(range.bytes, range.line_start, src.index.line_break) {
                    assert!(idx >= range.line_start && idx < range.line_end, "{name} chunk 行号越界: {idx} not in {}..{}", range.line_start, range.line_end);
                    from_chunks.push((idx, line.to_vec()));
                    count += 1;
                }
                assert_eq!(count, range.line_end - range.line_start, "{name} 块行数必须等于 line_end-line_start");
                expect_line = range.line_end;
            }
            assert_eq!(expect_line, src.line_count(), "{name} 块范围必须覆盖全部行");
            assert_eq!(from_chunks, raw, "{name} chunk_iter 展开必须与 raw_lines 逐项一致");
        }
    }

    #[test]
    fn stats_cancel_pre_cancelled_and_empty_tasks_short_circuit() {
        let src = named_source("stats-empty.log", b"ERROR Database\n", "utf-8");
        let layers = parity_layers();
        let token = CancelToken::new();
        token.cancel();
        assert!(matches!(
            compute_layer_stats_with_cancel(&src, &layers, None, Some(&token)),
            Err(CoreError::Cancelled)
        ));
        let no_tasks = parse_layers(&json!([
            {"id":"off","type":"FILTER","name":"off","enabled":false,"config":{"query":"ERROR"}}
        ]))
        .unwrap();
        let hook = test_hook::begin("stats-empty.log", None, None);
        let result = compute_layer_stats_with_cancel(&src, &no_tasks, None, Some(&token));
        assert_eq!(result.unwrap(), BTreeMap::new());
        assert_eq!(test_hook::install_calls(), 0, "无有效任务不得触发 parallel::install");
        drop(hook);
    }

    #[test]
    fn stats_cancel_during_scan_stops_at_checkpoint_and_returns_cancelled() {
        crate::parallel::configure_worker_limit(1).unwrap();
        let name = "stats-cancel-mid.log";
        let mut content = String::new();
        for i in 0..12000 {
            content.push_str(if i % 2 == 0 {
                "ERROR Database line\n"
            } else {
                "INFO line\n"
            });
        }
        let src = SourceFile::from_memory(name, content.into_bytes(), Some("utf-8"), 1).unwrap();
        let layers = parity_layers();
        let token = CancelToken::new();
        let hook = test_hook::begin(name, Some(2048), None);
        let result = std::thread::scope(|scope| {
            let token_inner = token.clone();
            let handle = scope
                .spawn(move || compute_layer_stats_with_cancel(&src, &layers, None, Some(&token_inner)));
            hook.wait_reached();
            token.cancel();
            hook.release();
            handle.join().unwrap()
        });
        assert!(matches!(result, Err(CoreError::Cancelled)));
        let scanned = test_hook::lines_scanned();
        assert!(scanned < 12000, "取消后不得完整扫描: {scanned}");
        assert!(scanned <= 2048 + 1024 + 2, "取消应在检查点后尽快退出: {scanned}");
        drop(hook);
        crate::parallel::configure_worker_limit(4).unwrap();
    }

    #[test]
    fn stats_cancel_during_parallel_scan_returns_cancelled_without_full_scan() {
        crate::parallel::configure_worker_limit(4).unwrap();
        let name = "stats-cancel-parallel.log";
        let mut content = String::new();
        for i in 0..60000 {
            content.push_str(if i % 2 == 0 {
                "ERROR Database line payload payload\n"
            } else {
                "INFO line payload payload\n"
            });
        }
        let src = SourceFile::from_memory(name, content.into_bytes(), Some("utf-8"), 1).unwrap();
        let layers = parity_layers();
        let token = CancelToken::new();
        let hook = test_hook::begin(name, Some(0), None);
        let result = std::thread::scope(|scope| {
            let token_inner = token.clone();
            let handle = scope
                .spawn(move || compute_layer_stats_with_cancel(&src, &layers, None, Some(&token_inner)));
            hook.wait_reached();
            token.cancel();
            hook.release();
            handle.join().unwrap()
        });
        assert!(matches!(result, Err(CoreError::Cancelled)));
        assert!(test_hook::lines_scanned() < 60000);
        drop(hook);
    }

    fn search_cfg(query: &str, regex: bool, case_sensitive: bool, whole_word: bool) -> SearchConfig {
        SearchConfig {
            query: query.to_string(),
            regex,
            case_sensitive,
            whole_word,
            mode: "highlight".into(),
            include_hidden: false,
        }
    }

    #[test]
    fn stats_input_key_ignores_visual_only_fields_and_matches_stats() {
        let src = source_of(
            b"ERROR Database connection\nINFO Database\nWARN Timeout\nERROR Other\nerror lower\n",
            "utf-8",
        );
        let base_json = json!([
            {"id":"f","type":"FILTER","name":"filter","enabled":true,"isLocked":false,"isCollapsed":false,
             "config":{"query":"ERROR","color":"#111111","opacity":10}},
            {"id":"h","type":"HIGHLIGHT","name":"h","enabled":true,"isLocked":false,"isCollapsed":false,
             "config":{"query":"ERROR","regex":false,"caseSensitive":false,"wholeWord":false,
                       "color":"#ff0000","opacity":100,"invert":false,"pattern":"Database","isSearch":true}},
            {"id":"lv","type":"LEVEL","name":"level","enabled":true,
             "config":{"levels":["ERROR","WARN"],"color":"#123456","opacity":80}},
            {"id":"off","type":"ROWTINT","name":"off","enabled":false,
             "config":{"query":"INFO","color":"#000000","opacity":50}}
        ]);
        let base_layers = parse_layers(&base_json).unwrap();
        let base_search = search_cfg("Database", false, false, false);
        let base_stats = compute_layer_stats(&src, &base_layers, Some(&base_search));
        assert!(!base_stats.is_empty());

        let variants = vec![
            ("visual_fields", json!([
                {"id":"f","type":"FILTER","name":"renamed filter","enabled":true,"isLocked":true,"isCollapsed":true,
                 "config":{"query":"ERROR","color":"#222222","opacity":99}},
                {"id":"h","type":"HIGHLIGHT","name":"renamed h","enabled":true,"isLocked":true,"isCollapsed":true,
                 "config":{"query":"ERROR","regex":false,"caseSensitive":false,"wholeWord":false,
                           "color":"#00ff00","opacity":1,"invert":true,"pattern":"Other","isSearch":false,
                           "fontWeight":700,"backgroundColor":"#abcdef"}},
                {"id":"lv","type":"LEVEL","name":"renamed level","enabled":true,
                 "config":{"levels":["ERROR","WARN"],"color":"#ffffff","opacity":1}},
                {"id":"off","type":"ROWTINT","name":"off renamed","enabled":false,
                 "config":{"query":"INFO","color":"#ffffff","opacity":1}}
            ])),
            ("reordered_json_keys_and_missing_false_bools", json!([
                {"id":"f","type":"FILTER","name":"filter","enabled":true,
                 "config":{"opacity":10,"color":"#111111","query":"ERROR"}},
                {"id":"h","type":"HIGHLIGHT","name":"h","enabled":true,
                 "config":{"opacity":100,"color":"#ff0000","pattern":"Database","isSearch":true,"invert":false,
                           "query":"ERROR"}},
                {"id":"lv","type":"LEVEL","name":"level","enabled":true,
                 "config":{"levels":["ERROR","WARN"]}},
                {"id":"off","type":"ROWTINT","name":"off","enabled":false,"config":{"query":"INFO"}}
            ])),
            ("non_bool_flags_normalize_false", json!([
                {"id":"f","type":"FILTER","name":"filter","enabled":true,
                 "config":{"query":"ERROR"}},
                {"id":"h","type":"HIGHLIGHT","name":"h","enabled":true,
                 "config":{"query":"ERROR","regex":"yes","caseSensitive":1,"wholeWord":null,
                           "pattern":"Other"}},
                {"id":"lv","type":"LEVEL","name":"level","enabled":true,
                 "config":{"levels":["ERROR","WARN"]}},
                {"id":"off","type":"ROWTINT","name":"off","enabled":false,"config":{"query":"INFO"}}
            ])),
        ];
        for (name, value) in variants {
            let layers = parse_layers(&value).unwrap();
            assert_eq!(
                stats_input_key(&src, &base_layers, Some(&base_search)),
                stats_input_key(&src, &layers, Some(&base_search)),
                "视觉-only/等价归一化变体键必须相等: {name}"
            );
            assert_eq!(
                compute_layer_stats(&src, &base_layers, Some(&base_search)),
                compute_layer_stats(&src, &layers, Some(&base_search)),
                "键相等时统计结果必须逐字段相等: {name}"
            );
        }

        // 搜索 mode/include_hidden 与空 query 等价性。
        let mut search_mode = base_search.clone();
        search_mode.mode = "filter".into();
        search_mode.include_hidden = true;
        assert_eq!(
            stats_input_key(&src, &base_layers, Some(&base_search)),
            stats_input_key(&src, &base_layers, Some(&search_mode)),
            "统计不读取搜索 mode/include_hidden，键必须相等"
        );
        assert_eq!(
            compute_layer_stats(&src, &base_layers, Some(&base_search)),
            compute_layer_stats(&src, &base_layers, Some(&search_mode))
        );
        let empty_search = search_cfg("", false, false, false);
        assert_eq!(
            stats_input_key(&src, &base_layers, None),
            stats_input_key(&src, &base_layers, Some(&empty_search)),
            "None 与空 query 搜索统计等价"
        );
        assert_eq!(
            compute_layer_stats(&src, &base_layers, None),
            compute_layer_stats(&src, &base_layers, Some(&empty_search))
        );

        // groupId 在有效父文件夹之间移动不改变有效 enabled；isSystemManaged=false/缺省等价。
        let grouped = |group_id: Option<&str>, system: Option<bool>| {
            let mut child = json!({
                "id":"h","type":"HIGHLIGHT","name":"h","enabled":true,
                "config":{"query":"ERROR"}
            });
            if let Some(g) = group_id {
                child["groupId"] = json!(g);
            }
            if let Some(s) = system {
                child["isSystemManaged"] = json!(s);
            }
            parse_layers(&json!([
                {"id":"p1","type":"FOLDER","name":"p1","enabled":true,"config":{}},
                {"id":"p2","type":"FOLDER","name":"p2","enabled":true,"config":{}},
                child
            ]))
            .unwrap()
        };
        let g1 = grouped(Some("p1"), None);
        let g2 = grouped(Some("p2"), Some(false));
        assert_eq!(stats_input_key(&src, &g1, None), stats_input_key(&src, &g2, None));
        assert_eq!(compute_layer_stats(&src, &g1, None), compute_layer_stats(&src, &g2, None));
    }

    #[test]
    fn stats_input_key_changes_for_stats_dependencies() {
        let src = source_of(
            b"ERROR Database connection\nINFO Database\nWARN Timeout\nERROR Other\nerror lower\n",
            "utf-8",
        );
        let base_json = json!([
            {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"ERROR"}},
            {"id":"h","type":"HIGHLIGHT","name":"h","enabled":true,
             "config":{"query":"Database","regex":false,"caseSensitive":false,"wholeWord":false}},
            {"id":"lv","type":"LEVEL","name":"lv","enabled":true,"config":{"levels":["ERROR","WARN"]}}
        ]);
        let base_layers = parse_layers(&base_json).unwrap();
        let base_search = search_cfg("Database", false, false, false);
        let base_key = stats_input_key(&src, &base_layers, Some(&base_search));

        let changed_layers = vec![
            ("query", json!([
                {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"ERROR"}},
                {"id":"h","type":"HIGHLIGHT","name":"h","enabled":true,
                 "config":{"query":"Timeout","regex":false,"caseSensitive":false,"wholeWord":false}},
                {"id":"lv","type":"LEVEL","name":"lv","enabled":true,"config":{"levels":["ERROR","WARN"]}}
            ])),
            ("regex", json!([
                {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"ERROR"}},
                {"id":"h","type":"HIGHLIGHT","name":"h","enabled":true,
                 "config":{"query":"Database","regex":true,"caseSensitive":false,"wholeWord":false}},
                {"id":"lv","type":"LEVEL","name":"lv","enabled":true,"config":{"levels":["ERROR","WARN"]}}
            ])),
            ("caseSensitive", json!([
                {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"ERROR"}},
                {"id":"h","type":"HIGHLIGHT","name":"h","enabled":true,
                 "config":{"query":"Database","regex":false,"caseSensitive":true,"wholeWord":false}},
                {"id":"lv","type":"LEVEL","name":"lv","enabled":true,"config":{"levels":["ERROR","WARN"]}}
            ])),
            ("wholeWord", json!([
                {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"ERROR"}},
                {"id":"h","type":"HIGHLIGHT","name":"h","enabled":true,
                 "config":{"query":"Database","regex":false,"caseSensitive":false,"wholeWord":true}},
                {"id":"lv","type":"LEVEL","name":"lv","enabled":true,"config":{"levels":["ERROR","WARN"]}}
            ])),
            ("enabled", json!([
                {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"ERROR"}},
                {"id":"h","type":"HIGHLIGHT","name":"h","enabled":false,
                 "config":{"query":"Database","regex":false,"caseSensitive":false,"wholeWord":false}},
                {"id":"lv","type":"LEVEL","name":"lv","enabled":true,"config":{"levels":["ERROR","WARN"]}}
            ])),
            ("id", json!([
                {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"ERROR"}},
                {"id":"h2","type":"HIGHLIGHT","name":"h","enabled":true,
                 "config":{"query":"Database","regex":false,"caseSensitive":false,"wholeWord":false}},
                {"id":"lv","type":"LEVEL","name":"lv","enabled":true,"config":{"levels":["ERROR","WARN"]}}
            ])),
            ("kind", json!([
                {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"ERROR"}},
                {"id":"h","type":"ROWTINT","name":"h","enabled":true,
                 "config":{"query":"Database","regex":false,"caseSensitive":false,"wholeWord":false}},
                {"id":"lv","type":"LEVEL","name":"lv","enabled":true,"config":{"levels":["ERROR","WARN"]}}
            ])),
            ("order", json!([
                {"id":"h","type":"HIGHLIGHT","name":"h","enabled":true,
                 "config":{"query":"Database","regex":false,"caseSensitive":false,"wholeWord":false}},
                {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"ERROR"}},
                {"id":"lv","type":"LEVEL","name":"lv","enabled":true,"config":{"levels":["ERROR","WARN"]}}
            ])),
            ("level_levels_subset", json!([
                {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"ERROR"}},
                {"id":"h","type":"HIGHLIGHT","name":"h","enabled":true,
                 "config":{"query":"Database","regex":false,"caseSensitive":false,"wholeWord":false}},
                {"id":"lv","type":"LEVEL","name":"lv","enabled":true,"config":{"levels":["ERROR"]}}
            ])),
            ("level_levels_order", json!([
                {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"ERROR"}},
                {"id":"h","type":"HIGHLIGHT","name":"h","enabled":true,
                 "config":{"query":"Database","regex":false,"caseSensitive":false,"wholeWord":false}},
                {"id":"lv","type":"LEVEL","name":"lv","enabled":true,"config":{"levels":["WARN","ERROR"]}}
            ])),
            ("level_levels_duplicate", json!([
                {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"ERROR"}},
                {"id":"h","type":"HIGHLIGHT","name":"h","enabled":true,
                 "config":{"query":"Database","regex":false,"caseSensitive":false,"wholeWord":false}},
                {"id":"lv","type":"LEVEL","name":"lv","enabled":true,"config":{"levels":["ERROR","WARN","WARN"]}}
            ])),
            ("level_levels_empty", json!([
                {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"ERROR"}},
                {"id":"h","type":"HIGHLIGHT","name":"h","enabled":true,
                 "config":{"query":"Database","regex":false,"caseSensitive":false,"wholeWord":false}},
                {"id":"lv","type":"LEVEL","name":"lv","enabled":true,"config":{"levels":[]}}
            ])),
            ("level_levels_missing", json!([
                {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"ERROR"}},
                {"id":"h","type":"HIGHLIGHT","name":"h","enabled":true,
                 "config":{"query":"Database","regex":false,"caseSensitive":false,"wholeWord":false}},
                {"id":"lv","type":"LEVEL","name":"lv","enabled":true,"config":{}}
            ])),
            ("level_levels_null", json!([
                {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"ERROR"}},
                {"id":"h","type":"HIGHLIGHT","name":"h","enabled":true,
                 "config":{"query":"Database","regex":false,"caseSensitive":false,"wholeWord":false}},
                {"id":"lv","type":"LEVEL","name":"lv","enabled":true,"config":{"levels":null}}
            ])),
            ("level_levels_non_array", json!([
                {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"ERROR"}},
                {"id":"h","type":"HIGHLIGHT","name":"h","enabled":true,
                 "config":{"query":"Database","regex":false,"caseSensitive":false,"wholeWord":false}},
                {"id":"lv","type":"LEVEL","name":"lv","enabled":true,"config":{"levels":"ERROR"}}
            ])),
        ];
        for (name, value) in changed_layers {
            let layers = parse_layers(&value).unwrap();
            assert_ne!(
                base_key,
                stats_input_key(&src, &layers, Some(&base_search)),
                "统计依赖变化必须改变键: {name}"
            );
        }
        // 缺失/null/显式默认列表归一化相同；空数组与非数组均无任务（键都省略 lv，但与本层默认列表不同）。
        let levels_key = |config: Value| {
            let layers = parse_layers(&json!([
                {"id":"lv","type":"LEVEL","name":"lv","enabled":true,"config":config}
            ]))
            .unwrap();
            stats_input_key(&src, &layers, None)
        };
        let default_list = json!({"levels":["INFO","WARN","ERROR","DEBUG","TRACE","FATAL"]});
        assert_eq!(levels_key(json!({})), levels_key(json!({"levels":null})));
        assert_eq!(levels_key(json!({})), levels_key(default_list));
        assert_ne!(levels_key(json!({})), levels_key(json!({"levels":[]})));
        assert_eq!(levels_key(json!({"levels":[]})), levels_key(json!({"levels":"ERROR"})));
        assert_eq!(
            levels_key(json!({"levels":["ERROR",3,"",null,"WARN"]})),
            levels_key(json!({"levels":["ERROR","WARN"]}))
        );
        let mixed_layers = parse_layers(&json!([
            {"id":"lv","type":"LEVEL","name":"lv","enabled":true,
             "config":{"levels":["ERROR", 3, "", null, "WARN"]}}
        ]))
        .unwrap();
        let warn_layers = parse_layers(&json!([
            {"id":"lv","type":"LEVEL","name":"lv","enabled":true,
             "config":{"levels":["ERROR", "WARN"]}}
        ]))
        .unwrap();
        assert_eq!(
            stats_input_key(&src, &mixed_layers, None),
            stats_input_key(&src, &warn_layers, None),
            "非字符串/空串过滤后等价于同有效列表"
        );
        assert_eq!(
            compute_layer_stats(&src, &mixed_layers, None),
            compute_layer_stats(&src, &warn_layers, None)
        );

        // 搜索依赖变化。
        for (name, search) in [
            ("search_query", search_cfg("Timeout", false, false, false)),
            ("search_regex", search_cfg("Database", true, false, false)),
            ("search_case", search_cfg("Database", false, true, false)),
            ("search_whole", search_cfg("Database", false, false, true)),
        ] {
            assert_ne!(
                base_key,
                stats_input_key(&src, &base_layers, Some(&search)),
                "搜索依赖变化必须改变键: {name}"
            );
        }
        assert_ne!(
            base_key,
            stats_input_key(&src, &base_layers, None),
            "移除搜索任务必须改变键"
        );

        // 源身份字段变化。
        let src_gen2 = SourceFile::from_memory(
            "stats.log",
            b"ERROR Database connection\nINFO Database\nWARN Timeout\nERROR Other\nerror lower\n".to_vec(),
            Some("utf-8"),
            2,
        )
        .unwrap();
        assert_ne!(base_key, stats_input_key(&src_gen2, &base_layers, Some(&base_search)));
        let src_changed = source_of(b"INFO only\n", "utf-8");
        assert_ne!(base_key, stats_input_key(&src_changed, &base_layers, Some(&base_search)));
        let mut utf16 = vec![0xFF, 0xFE];
        for unit in "ERROR Database connection\nINFO Database\nWARN Timeout\nERROR Other\nerror lower\n".encode_utf16() {
            utf16.extend_from_slice(&unit.to_le_bytes());
        }
        let src_utf16 = SourceFile::from_memory("stats.log", utf16, Some("utf-16le"), 1).unwrap();
        assert_ne!(base_key, stats_input_key(&src_utf16, &base_layers, Some(&base_search)));
        let cutoff_full = src.cutoff_view(src.size, src.generation);
        assert_ne!(base_key, stats_input_key(&cutoff_full, &base_layers, Some(&base_search)));
        let cutoff_partial = src.cutoff_view(10, src.generation);
        assert_ne!(
            stats_input_key(&cutoff_full, &base_layers, Some(&base_search)),
            stats_input_key(&cutoff_partial, &base_layers, Some(&base_search))
        );

        // groupId/isSystemManaged 通过 parse_layers 有效 enabled 影响键。
        let grouped = |parent_enabled: bool, group_id: Option<&str>, system: bool| {
            let mut child = json!({
                "id":"h","type":"HIGHLIGHT","name":"h","enabled":true,"config":{"query":"ERROR"}
            });
            if let Some(g) = group_id {
                child["groupId"] = json!(g);
            }
            child["isSystemManaged"] = json!(system);
            parse_layers(&json!([
                {"id":"p","type":"FOLDER","name":"p","enabled":parent_enabled,"config":{}},
                child
            ]))
            .unwrap()
        };
        let enabled = grouped(true, Some("p"), false);
        let disabled_parent = grouped(false, Some("p"), false);
        let system_managed = grouped(true, Some("p"), true);
        let no_group = grouped(true, None, false);
        assert_ne!(stats_input_key(&src, &enabled, None), stats_input_key(&src, &disabled_parent, None));
        assert_ne!(stats_input_key(&src, &enabled, None), stats_input_key(&src, &system_managed, None));
        assert_eq!(stats_input_key(&src, &enabled, None), stats_input_key(&src, &no_group, None));
        assert_ne!(compute_layer_stats(&src, &enabled, None), compute_layer_stats(&src, &disabled_parent, None));
        assert_eq!(compute_layer_stats(&src, &enabled, None), compute_layer_stats(&src, &no_group, None));
    }

    #[test]
    fn stats_input_key_equal_implies_equal_stats_matrix() {
        let src = source_of(
            b"ERROR Database connection\nINFO Database\nWARN Timeout\nERROR Other\nerror lower\n",
            "utf-8",
        );
        let search_a = search_cfg("Database", false, false, false);
        let search_b = search_cfg("Timeout", false, false, false);
        let configs: Vec<(&str, Value, Option<SearchConfig>)> = vec![
            (
                "base",
                json!([
                    {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"ERROR"}},
                    {"id":"h","type":"HIGHLIGHT","name":"h","enabled":true,
                     "config":{"query":"Database","color":"#ff0000","opacity":100}},
                    {"id":"lv","type":"LEVEL","name":"lv","enabled":true,"config":{"levels":["ERROR","WARN"]}}
                ]),
                Some(search_a.clone()),
            ),
            (
                "visual_color",
                json!([
                    {"id":"f","type":"FILTER","name":"f2","enabled":true,"config":{"query":"ERROR","color":"#000"}},
                    {"id":"h","type":"HIGHLIGHT","name":"h2","enabled":true,
                     "config":{"query":"Database","color":"#00ff00","opacity":20}},
                    {"id":"lv","type":"LEVEL","name":"lv2","enabled":true,
                     "config":{"levels":["ERROR","WARN"],"color":"#fff"}}
                ]),
                Some(search_a.clone()),
            ),
            (
                "query_b",
                json!([
                    {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"ERROR"}},
                    {"id":"h","type":"HIGHLIGHT","name":"h","enabled":true,
                     "config":{"query":"Timeout","color":"#ff0000"}},
                    {"id":"lv","type":"LEVEL","name":"lv","enabled":true,"config":{"levels":["ERROR","WARN"]}}
                ]),
                Some(search_a.clone()),
            ),
            (
                "search_b",
                json!([
                    {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"ERROR"}},
                    {"id":"h","type":"HIGHLIGHT","name":"h","enabled":true,
                     "config":{"query":"Database","color":"#ff0000"}},
                    {"id":"lv","type":"LEVEL","name":"lv","enabled":true,"config":{"levels":["ERROR","WARN"]}}
                ]),
                Some(search_b),
            ),
            (
                "empty",
                json!([
                    {"id":"off","type":"FILTER","name":"off","enabled":false,"config":{"query":"ERROR"}},
                    {"id":"empty","type":"HIGHLIGHT","name":"empty","enabled":true,"config":{"query":""}}
                ]),
                None,
            ),
        ];
        let entries: Vec<_> = configs
            .into_iter()
            .map(|(name, value, search)| {
                let layers = parse_layers(&value).unwrap();
                let key = stats_input_key(&src, &layers, search.as_ref());
                let stats = compute_layer_stats(&src, &layers, search.as_ref());
                (name, key, stats)
            })
            .collect();
        let mut equal_pairs = 0usize;
        let mut diff_pairs = 0usize;
        for i in 0..entries.len() {
            for j in 0..entries.len() {
                let (name_i, key_i, stats_i) = &entries[i];
                let (name_j, key_j, stats_j) = &entries[j];
                if key_i == key_j {
                    equal_pairs += 1;
                    assert_eq!(
                        stats_i, stats_j,
                        "键相等必须统计逐字段相等: {name_i} vs {name_j}"
                    );
                } else {
                    diff_pairs += 1;
                }
            }
        }
        assert!(equal_pairs >= 4, "对拍矩阵必须包含键相等组合: {equal_pairs}");
        assert!(diff_pairs >= 4, "对拍矩阵必须包含依赖变化组合: {diff_pairs}");
        assert_eq!(entries[0].1, entries[1].1, "base 与视觉-only 变体键必须相等");
        assert_ne!(entries[0].1, entries[2].1, "query 变化键必须不等");
        assert_ne!(entries[0].1, entries[3].1, "search 变化键必须不等");
    }

}
