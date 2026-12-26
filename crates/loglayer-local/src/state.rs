//! 本地主机状态：会话、工作区文档、书签与版本化查询结果。

use crate::access::AccessPolicy;
use crate::cache::PlanCache;
use loglayer_protocol::{
    BookmarkEntry, FileSnapshot, FileWatchStatus, LayerDto, Principal, RpcEvent, RpcEventKind,
    SearchConfigDto, SearchMode, SourceId, SourceVersion, WatchState, WorkspaceDescriptor,
    WorkspaceSnapshot,
};
use loglayer_core::cancel::CancelToken;
use loglayer_core::compressed::{is_gzip_path, materialize_gzip};
use loglayer_core::json_data::{detect_json_lines, JsonLinesInfo};
use loglayer_core::layers::{transform_content, LayerSpec, SearchConfig};
use loglayer_core::plan::{PlanResult, ENGINE_VERSION};
use loglayer_core::source::SourceFile;
use loglayer_core::time_index::{empty_time_summary_cache, TimeSummaryCache};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;

pub const DEFAULT_CACHE_MB: u64 = 2048;

#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
pub struct WorkspaceDoc {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub kv: BTreeMap<String, String>,
    #[serde(default)]
    pub files: Vec<Value>,
}

fn default_version() -> u32 {
    2
}

pub struct Session {
    pub instance_id: String,
    pub source: Arc<SourceFile>,
    pub source_path: PathBuf,
    pub compressed: bool,
    pub json_info: JsonLinesInfo,
    pub layers: Vec<LayerSpec>,
    pub layers_json: String,
    pub search_config: Option<SearchConfig>,
    pub result: Arc<PlanResult>,
    pub time_summaries: TimeSummaryCache,
    pub bookmarks: BTreeMap<u64, String>,
    pub revision: u64,
    pub sequence: u64,
    pub generation: u64,
    pub watch_generation: u64,
    pub appended_total: u64,
    pub watch_change: String,
    pub last_size: u64,
    pub last_mtime_ns: i128,
    pub file_dev: u64,
    pub file_ino: u64,
    /// 会话内请求栅栏：新查询递增并取消旧任务，提交时校验。
    pub job_seq: u64,
    pub active_cancel: Option<CancelToken>,
    pub watch_job_seq: u64,
    pub watch_cancel: Option<CancelToken>,
}

impl Session {
    pub fn metadata_fields(&self) -> serde_json::Map<String, Value> {
        let mut obj = serde_json::Map::new();
        let name = self
            .source_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        obj.insert("name".into(), json!(name));
        obj.insert("size".into(), json!(self.source.size));
        obj.insert("lineCount".into(), json!(self.source.line_count()));
        obj.insert("path".into(), json!(self.source_path.to_string_lossy()));
        obj.insert("encoding".into(), json!(self.source.encoding));
        obj.insert("encodingLabel".into(), json!(self.source.encoding_label));
        obj.insert("encodingSource".into(), json!(self.source.encoding_source));
        obj.insert("jsonLines".into(), json!(self.json_info.is_json_lines));
        obj.insert("jsonFieldPaths".into(), json!(self.json_info.field_paths));
        let mut values = serde_json::Map::new();
        for (path, vals) in &self.json_info.field_values {
            values.insert(path.clone(), json!(vals));
        }
        obj.insert("jsonFieldValues".into(), Value::Object(values));
        obj
    }

    pub fn file_loaded_json(&self) -> String {
        Value::Object(self.metadata_fields()).to_string()
    }

    pub fn source_id(&self) -> SourceId {
        SourceId(format!(
            "src-{:016x}",
            fnv1a_hash(self.source_path.to_string_lossy().as_bytes())
        ))
    }

    pub fn source_version(&self) -> SourceVersion {
        let sample = self.source.sample();
        let mut fp_input = Vec::with_capacity(sample.len() + 32);
        fp_input.extend_from_slice(sample);
        fp_input.extend_from_slice(&self.source.size.to_le_bytes());
        fp_input.extend_from_slice(self.source.encoding.as_bytes());
        SourceVersion {
            source_id: self.source_id(),
            generation: self.generation,
            size: self.source.size,
            fingerprint: format!("{:016x}", fnv1a_hash(&fp_input)),
            encoding: self.source.encoding.clone(),
            cutoff_bytes: None,
        }
    }

    pub fn layers_dto(&self) -> Vec<LayerDto> {
        if let Ok(value) = serde_json::from_str::<Value>(&self.layers_json) {
            if let Ok(entries) = serde_json::from_value::<Vec<LayerDto>>(value) {
                return entries;
            }
        }
        self.layers
            .iter()
            .map(|layer| LayerDto {
                id: layer.id.clone(),
                kind: layer.kind.clone(),
                name: layer.name.clone(),
                enabled: layer.enabled,
                is_locked: None,
                is_collapsed: None,
                is_system_managed: None,
                group_id: None,
                config: layer
                    .config
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect(),
            })
            .collect()
    }

    pub fn search_dto(&self) -> Option<SearchConfigDto> {
        self.search_config.as_ref().map(|cfg| SearchConfigDto {
            query: cfg.query.clone(),
            regex: cfg.regex,
            case_sensitive: cfg.case_sensitive,
            whole_word: cfg.whole_word,
            mode: SearchMode::parse(&cfg.mode).unwrap_or_default(),
        })
    }

    pub fn bookmarks_dto(&self) -> Vec<BookmarkEntry> {
        self.bookmarks
            .iter()
            .map(|(line, comment)| BookmarkEntry {
                line_index: *line,
                comment: comment.clone(),
                anchor: None,
            })
            .collect()
    }

    pub fn watch_status(&self, file_id: &str) -> FileWatchStatus {
        let state_label = if self.compressed {
            WatchState::Unavailable
        } else {
            WatchState::Ready
        };
        self.watch_status_with_state(file_id, state_label)
    }

    pub fn watch_status_with_state(&self, file_id: &str, state_label: WatchState) -> FileWatchStatus {
        FileWatchStatus {
            file_id: file_id.to_string(),
            session_id: self.instance_id.clone(),
            revision: self.revision,
            sequence: self.sequence,
            generation: self.watch_generation,
            appended_total: self.appended_total,
            state: state_label,
            change: self.watch_change.clone(),
            raw_line_count: self.source.line_count(),
            line_count: self.visible_len(),
            match_count: self.match_len() as u64,
            size: self.source.size,
        }
    }

    pub fn to_file_snapshot(&self, file_id: &str) -> FileSnapshot {
        let name = self
            .source_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        FileSnapshot {
            file_id: file_id.to_string(),
            source_id: self.source_id(),
            source_version: self.source_version(),
            name,
            size: self.source.size,
            line_count: self.source.line_count(),
            visible_len: self.visible_len(),
            match_count: self.match_len() as u64,
            encoding: self.source.encoding.clone(),
            encoding_label: self.source.encoding_label.clone(),
            encoding_source: self.source.encoding_source.clone(),
            json_lines: self.json_info.is_json_lines,
            json_field_paths: self.json_info.field_paths.clone(),
            json_field_values: self
                .json_info
                .field_values
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
            layers: self.layers_dto(),
            search: self.search_dto(),
            revision: self.revision,
            bookmarks: self.bookmarks_dto(),
            watch: Some(self.watch_status(file_id)),
        }
    }

    pub fn visible_len(&self) -> u64 {
        self.result.visible_len
    }

    pub fn match_len(&self) -> usize {
        self.result.matches.len()
    }

    pub fn physical_to_visual(&self, physical: u64) -> u64 {
        let Some(visible) = &self.result.visible else {
            return physical;
        };
        if visible.is_empty() {
            return 0;
        }
        if visible.contains(physical) {
            visible.rank_lt(physical)
        } else {
            let before = visible.rank_lt(physical);
            if before > 0 {
                before - 1
            } else {
                0
            }
        }
    }

    pub fn search_match_rank_to_visual(&self, rank: i64) -> i64 {
        if rank < 0 {
            return -1;
        }
        let Some(physical) = self.result.matches.select(rank as u64) else {
            return -1;
        };
        self.physical_to_visual(physical) as i64
    }

    pub fn nearest_search_rank(&self, current_index: i64, direction: &str) -> i64 {
        let matches = &self.result.matches;
        if matches.is_empty() {
            return -1;
        }
        let current_physical: i64 = match &self.result.visible {
            Some(visible)
                if current_index >= 0 && (current_index as u64) < visible.count() =>
            {
                visible.select(current_index as u64).unwrap_or(0) as i64
            }
            _ => current_index,
        };
        let rank_le = if current_physical < 0 {
            0u64
        } else {
            matches.rank_lt(current_physical as u64 + 1)
        };
        if direction == "next" {
            if rank_le < matches.count() {
                rank_le as i64
            } else {
                0
            }
        } else {
            let mut target = rank_le as i64 - 1;
            if target >= 0 && matches.select(target as u64) == Some(current_physical as u64) {
                target -= 1;
            }
            if target >= 0 {
                target
            } else {
                matches.len() as i64 - 1
            }
        }
    }

    pub fn read_visible_lines(&self, start: u64, count: usize) -> Vec<Value> {
        if count == 0 {
            return Vec::new();
        }
        let total = self.visible_len();
        if start >= total {
            return Vec::new();
        }
        let end = (start + count as u64).min(total);
        let expected = (end - start) as usize;
        let need_transform = self.layers.iter().any(|l| {
            l.enabled
                && matches!(
                    l.kind.as_str(),
                    "TRANSFORM" | "REPLACE" | "demo.basics:anonymize"
                )
        });
        let mut out: Vec<Value> = Vec::with_capacity(expected);
        if self.result.visible.is_none() {
            let mut window = self.source.read_physical_window(start, expected);
            for (offset, content) in window.drain(..).enumerate() {
                let physical = start + offset as u64;
                match content {
                    Some(mut text) => {
                        if need_transform {
                            text = transform_content(&text, &self.layers);
                        }
                        out.push(json!({"index": physical, "content": text}));
                    }
                    None => out.push(Value::Null),
                }
            }
        } else {
            let visible = self.result.visible.as_ref().unwrap();
            for visual in start..end {
                let Some(physical) = visible.select(visual) else {
                    out.push(Value::Null);
                    continue;
                };
                match self.source.read_physical(physical) {
                    Some(mut text) => {
                        if need_transform {
                            text = transform_content(&text, &self.layers);
                        }
                        out.push(json!({"index": physical, "content": text}));
                    }
                    None => out.push(Value::Null),
                }
            }
        }
        out
    }

    pub fn read_lines_by_indices(&self, indices: &[u64]) -> Vec<Value> {
        let mut out = Vec::new();
        for &idx in indices.iter().take(100) {
            if let Some(text) = self.source.read_physical_trimmed(idx) {
                let text = if idx < self.source.line_count() {
                    transform_content(&text, &self.layers)
                } else {
                    text
                };
                let text: String = text.chars().take(200).collect();
                out.push(json!({"index": idx, "text": text}));
            }
        }
        out
    }

    pub fn search_results_page(&self, start_rank: i64, count: i64) -> Vec<Value> {
        let matches = &self.result.matches;
        let start = start_rank.max(0) as u64;
        let limit = count.clamp(1, 200) as u64;
        let end = (start + limit).min(matches.count());
        let mut rows = Vec::new();
        for rank in start..end {
            let Some(physical) = matches.select(rank) else {
                continue;
            };
            let (visual, hidden) = match &self.result.visible {
                None => (physical as i64, false),
                Some(visible) => {
                    if visible.contains(physical) {
                        (visible.rank_lt(physical) as i64, false)
                    } else {
                        (-1, true)
                    }
                }
            };
            let content = if !hidden {
                self.source
                    .read_physical(physical)
                    .map(|t| transform_content(&t, &self.layers))
                    .unwrap_or_default()
            } else {
                self.source
                    .read_physical_trimmed(physical)
                    .map(|t| transform_content(&t, &self.layers))
                    .unwrap_or_default()
            };
            rows.push(json!({
                "rank": rank,
                "visualIndex": visual,
                "content": content,
                "hidden": hidden,
            }));
        }
        rows
    }

    pub fn visible_bookmarks_json(&self) -> Value {
        let mut map = serde_json::Map::new();
        let line_count = self.source.line_count();
        for (&idx, comment) in &self.bookmarks {
            if idx < line_count || line_count == 0 {
                map.insert(idx.to_string(), json!(comment));
            }
        }
        Value::Object(map)
    }

    pub fn bookmark_nearest_visual(&self, current_index: i64, direction: &str) -> i64 {
        if self.bookmarks.is_empty() {
            return -1;
        }
        let line_count = self.source.line_count();
        let keys: Vec<u64> = self
            .bookmarks
            .keys()
            .copied()
            .filter(|&idx| idx < line_count)
            .collect();
        if keys.is_empty() {
            return -1;
        }
        let current_physical: i64 = match &self.result.visible {
            Some(visible)
                if current_index >= 0 && (current_index as u64) < visible.count() =>
            {
                visible.select(current_index as u64).unwrap_or(0) as i64
            }
            _ => current_index,
        };
        let target = if direction == "next" {
            keys.iter()
                .copied()
                .find(|&k| k as i64 > current_physical)
                .unwrap_or(keys[0])
        } else {
            keys.iter()
                .rev()
                .copied()
                .find(|&k| (k as i64) < current_physical)
                .unwrap_or(*keys.last().unwrap())
        };
        self.physical_to_visual(target) as i64
    }
}

pub struct AppState {
    pub sessions: Mutex<HashMap<String, Arc<Mutex<Session>>>>,
    pub workspace_dir: Mutex<Option<PathBuf>>,
    pub workspaces: Mutex<HashMap<PathBuf, WorkspaceDoc>>,
    pub cache_size_mb: Mutex<u64>,
    pub max_workers: Mutex<usize>,
    pub plan_cache: Mutex<PlanCache>,
    pub access_policy: Mutex<AccessPolicy>,
    pub tx: broadcast::Sender<String>,
    /// 类型化 RPC 事件广播（带单调 sequence/revision）。
    pub rpc_events: broadcast::Sender<RpcEvent>,
    pub workspace_revision: AtomicU64,
    pub event_sequence: AtomicU64,
    pub pending_cli_paths: Mutex<Vec<String>>,
    pub generation: AtomicU64,
    pub computed_count: AtomicU64,
}

impl AppState {
    pub fn new() -> Self {
        let (tx, _rx) = broadcast::channel(256);
        let (rpc_events, _rpc_rx) = broadcast::channel(1024);
        Self {
            sessions: Mutex::new(HashMap::new()),
            workspace_dir: Mutex::new(None),
            workspaces: Mutex::new(HashMap::new()),
            cache_size_mb: Mutex::new(DEFAULT_CACHE_MB),
            max_workers: Mutex::new(4),
            plan_cache: Mutex::new(PlanCache::new(DEFAULT_CACHE_MB * 1024 * 1024)),
            access_policy: Mutex::new(AccessPolicy::default()),
            tx,
            rpc_events,
            workspace_revision: AtomicU64::new(0),
            event_sequence: AtomicU64::new(0),
            pending_cli_paths: Mutex::new(Vec::new()),
            generation: AtomicU64::new(0),
            computed_count: AtomicU64::new(0),
        }
    }

    pub fn emit(&self, signal: &str, args: Vec<Value>) {
        let msg = json!({"signal": signal, "args": args}).to_string();
        let _ = self.tx.send(msg);
    }

    pub fn workspace_revision(&self) -> u64 {
        self.workspace_revision.load(Ordering::SeqCst)
    }

    pub fn bump_workspace_revision(&self) -> u64 {
        self.workspace_revision.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub fn event_sequence(&self) -> u64 {
        self.event_sequence.load(Ordering::SeqCst)
    }

    pub fn emit_rpc_event(&self, event: RpcEventKind) -> RpcEvent {
        let sequence = self.event_sequence.fetch_add(1, Ordering::SeqCst) + 1;
        let ev = RpcEvent {
            sequence,
            workspace_revision: self.workspace_revision(),
            event,
        };
        let _ = self.rpc_events.send(ev.clone());
        ev
    }

    pub fn file_snapshot(&self, file_id: &str) -> Option<FileSnapshot> {
        let arc = self.get_session(file_id)?;
        let session = arc.lock().unwrap();
        Some(session.to_file_snapshot(file_id))
    }

    pub fn workspace_descriptor(&self) -> Option<WorkspaceDescriptor> {
        let root = self.current_workspace_dir()?;
        let name = root
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "workspace".to_string());
        Some(WorkspaceDescriptor {
            id: SourceId(format!(
                "ws-{:016x}",
                fnv1a_hash(root.to_string_lossy().as_bytes())
            )),
            name,
            display_root: None,
        })
    }

    /// 构造权威快照：仅包含已提交状态与不透明源引用，不含绝对路径。
    pub fn workspace_snapshot(&self) -> WorkspaceSnapshot {
        let mut ids: Vec<String> = self.sessions.lock().unwrap().keys().cloned().collect();
        ids.sort();
        let mut open_files = Vec::with_capacity(ids.len());
        for file_id in ids {
            if let Some(snapshot) = self.file_snapshot(&file_id) {
                open_files.push(snapshot);
            }
        }
        WorkspaceSnapshot {
            workspace_revision: self.workspace_revision(),
            event_sequence: self.event_sequence(),
            principal: Principal::local(),
            workspace: self.workspace_descriptor(),
            open_files,
            pending_cli_files: self.pending_cli_paths.lock().unwrap().len(),
        }
    }

    pub fn current_workspace_dir(&self) -> Option<PathBuf> {
        self.workspace_dir.lock().unwrap().clone()
    }

    pub fn set_workspace_dir(&self, dir: PathBuf) {
        let mut guard = self.workspace_dir.lock().unwrap();
        if guard.is_none() {
            *guard = Some(dir);
        }
    }

    pub fn workspace_root_for(&self, folder_path: Option<&str>) -> Option<PathBuf> {
        if let Some(fp) = folder_path.filter(|s| !s.trim().is_empty()) {
            let root = PathBuf::from(fp);
            let mut guard = self.workspace_dir.lock().unwrap();
            if guard.as_ref() != Some(&root) {
                *guard = Some(root.clone());
            }
            return Some(root);
        }
        self.current_workspace_dir()
    }

    fn doc_path(root: &Path) -> PathBuf {
        root.join(".loglayer").join("workspace.json")
    }

    fn load_doc(root: &Path) -> WorkspaceDoc {
        let path = Self::doc_path(root);
        if let Ok(text) = fs::read_to_string(&path) {
            if let Ok(doc) = serde_json::from_str::<WorkspaceDoc>(&text) {
                return doc;
            }
            // 损坏时保留备份并回退为空文档
            let backup = path.with_extension("corrupt.json");
            let _ = fs::rename(&path, backup);
        }
        WorkspaceDoc {
            version: 2,
            kv: BTreeMap::new(),
            files: Vec::new(),
        }
    }

    fn persist_doc(root: &Path, doc: &WorkspaceDoc) {
        let log_dir = root.join(".loglayer");
        if fs::create_dir_all(&log_dir).is_err() {
            return;
        }
        let path = log_dir.join("workspace.json");
        let tmp = log_dir.join("workspace.json.tmp");
        if let Ok(text) = serde_json::to_string_pretty(doc) {
            if fs::write(&tmp, text).is_ok() {
                let _ = fs::rename(&tmp, &path);
            }
        }
    }

    pub fn with_workspace<F, R>(&self, folder_path: Option<&str>, f: F) -> Option<R>
    where
        F: FnOnce(&mut WorkspaceDoc, &Path) -> R,
    {
        let root = self.workspace_root_for(folder_path)?;
        let mut docs = self.workspaces.lock().unwrap();
        let doc = docs
            .entry(root.clone())
            .or_insert_with(|| Self::load_doc(&root));
        let result = f(doc, &root);
        Self::persist_doc(&root, doc);
        Some(result)
    }

    pub fn get_workspace_state(&self, key: &str, folder_path: Option<&str>) -> String {
        self.with_workspace(folder_path, |doc, _| {
            doc.kv.get(key).cloned().unwrap_or_default()
        })
        .unwrap_or_default()
    }

    pub fn put_workspace_state(&self, folder_path: Option<&str>, key: &str, value: &str) -> bool {
        self.with_workspace(folder_path, |doc, _| {
            doc.kv.insert(key.to_string(), value.to_string());
            true
        })
        .unwrap_or(false)
    }

    pub fn get_workspace_files(&self, folder_path: Option<&str>) -> Vec<Value> {
        self.with_workspace(folder_path, |doc, _| doc.files.clone())
            .unwrap_or_default()
    }

    pub fn put_workspace_files(&self, folder_path: Option<&str>, files: Vec<Value>) -> bool {
        let root = match self.workspace_root_for(folder_path) {
            Some(r) => r,
            None => return false,
        };
        let stored: Vec<Value> = files
            .into_iter()
            .map(|mut entry| {
                if let Some(obj) = entry.as_object_mut() {
                    if let Some(path) = obj
                        .get("path")
                        .and_then(Value::as_str)
                        .map(|s| s.to_string())
                    {
                        obj.insert("path".into(), json!(to_stored_path(&root, &path)));
                    }
                }
                entry
            })
            .collect();
        self.with_workspace(folder_path, |doc, _| {
            doc.files = stored.clone();
            true
        })
        .unwrap_or(false)
    }

    pub fn remove_workspace_file(&self, folder_path: Option<&str>, path: &str) -> bool {
        let root = match self.workspace_root_for(folder_path) {
            Some(r) => r,
            None => return false,
        };
        let stored = to_stored_path(&root, path);
        self.with_workspace(folder_path, |doc, _| {
            doc.files.retain(|entry| {
                let p = entry.get("path").and_then(Value::as_str).unwrap_or("");
                p != path && p != stored
            });
            true
        })
        .unwrap_or(false)
    }

    pub fn save_workspace_config(&self, folder_path: &str, config_json: &str) -> bool {
        let Ok(config) = serde_json::from_str::<Value>(config_json) else {
            return false;
        };
        let root = match self.workspace_root_for(Some(folder_path)) {
            Some(r) => r,
            None => return false,
        };
        let Some(obj) = config.as_object() else {
            return false;
        };
        let files = obj
            .get("files")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let stored: Vec<Value> = files
            .into_iter()
            .map(|mut entry| {
                if let Some(eobj) = entry.as_object_mut() {
                    if let Some(path) = eobj
                        .get("path")
                        .and_then(Value::as_str)
                        .map(|s| s.to_string())
                    {
                        eobj.insert("path".into(), json!(to_stored_path(&root, &path)));
                    }
                }
                entry
            })
            .collect();
        let active = obj
            .get("activeFilePath")
            .and_then(Value::as_str)
            .map(|p| to_stored_path(&root, p))
            .unwrap_or_default();
        self.with_workspace(Some(folder_path), |doc, _| {
            if !stored.is_empty() {
                doc.files = stored.clone();
            }
            doc.kv.insert("activeFilePath".into(), active.clone());
            true
        })
        .unwrap_or(false)
    }

    pub fn load_workspace_config(&self, folder_path: &str) -> String {
        if self.workspace_root_for(Some(folder_path)).is_none() {
            return String::new();
        }
        self.with_workspace(Some(folder_path), |doc, _| {
            if doc.files.is_empty() {
                return String::new();
            }
            let active = doc
                .kv
                .get("activeFilePath")
                .cloned()
                .filter(|s| !s.is_empty());
            let value = json!({
                "version": 2,
                "lastModified": "",
                "files": doc.files,
                "activeFilePath": active,
            });
            value.to_string()
        })
        .unwrap_or_default()
    }

    pub fn bookmark_key(root: Option<&Path>, source_path: &Path) -> String {
        let stored = match root {
            Some(root) => to_stored_path(root, &source_path.to_string_lossy()),
            None => source_path.to_string_lossy().to_string(),
        };
        format!("bookmarks.{stored}")
    }

    pub fn load_bookmarks(&self, source_path: &Path) -> BTreeMap<u64, String> {
        let root = self.current_workspace_dir();
        let key = Self::bookmark_key(root.as_deref(), source_path);
        let raw = self.get_workspace_state(&key, None);
        if raw.is_empty() {
            return BTreeMap::new();
        }
        let Ok(Value::Object(map)) = serde_json::from_str::<Value>(&raw) else {
            return BTreeMap::new();
        };
        let mut out = BTreeMap::new();
        for (k, v) in map {
            if let (Ok(idx), Some(comment)) = (k.parse::<u64>(), v.as_str()) {
                out.insert(idx, comment.to_string());
            }
        }
        out
    }

    pub fn save_bookmarks(&self, source_path: &Path, bookmarks: &BTreeMap<u64, String>) {
        let root = self.current_workspace_dir();
        let key = Self::bookmark_key(root.as_deref(), source_path);
        let mut map = serde_json::Map::new();
        for (k, v) in bookmarks {
            map.insert(k.to_string(), json!(v));
        }
        let value = Value::Object(map).to_string();
        self.put_workspace_state(None, &key, &value);
    }

    pub fn access_policy(&self) -> AccessPolicy {
        self.access_policy.lock().unwrap().clone()
    }

    pub fn set_access_policy(&self, policy: AccessPolicy) {
        *self.access_policy.lock().unwrap() = policy;
    }

    pub fn path_allowed(&self, path: &str) -> bool {
        self.access_policy().path_allowed(path)
    }

    pub fn get_session(&self, file_id: &str) -> Option<Arc<Mutex<Session>>> {
        self.sessions.lock().unwrap().get(file_id).cloned()
    }

}

fn to_stored_path(root: &Path, abs_path: &str) -> String {
    if abs_path.is_empty() {
        return String::new();
    }
    let path = Path::new(abs_path);
    if let Ok(rel) = path.strip_prefix(root) {
        if !rel.starts_with("..") {
            return rel.to_string_lossy().replace('\\', "/");
        }
    }
    abs_path.to_string()
}

fn fnv1a_hash(data: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in data {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn fnv1a_hex(data: &[u8]) -> String {
    format!("{:016x}", fnv1a_hash(data))
}

/// 缓存键：源版本（generation/编码/大小/行数）+ 计划配置 + 引擎版本。
pub fn plan_cache_key(source: &SourceFile, layers_key: &str, search_key: &str) -> String {
    let layers_hash = fnv1a_hex(layers_key.as_bytes());
    let search_hash = fnv1a_hex(search_key.as_bytes());
    format!(
        "engine={ENGINE_VERSION}|gen={}|encoding={}|size={}|lines={}|layers={}|search={}",
        source.generation,
        source.encoding,
        source.size,
        source.line_count(),
        layers_hash,
        search_hash
    )
}

pub fn layers_allow_cache(layers: &[LayerSpec]) -> bool {
    !layers
        .iter()
        .any(|layer| layer.enabled && layer.kind == "RELATIVE_TIME_FILTER")
}

impl Session {
    pub fn open(
        state: &AppState,
        _file_id: &str,
        file_path: &str,
        requested_encoding: Option<&str>,
    ) -> Result<Session, loglayer_core::CoreError> {
        let raw_path = PathBuf::from(file_path);
        let resolved = if raw_path.exists() {
            raw_path
        } else {
            std::env::current_dir().unwrap_or_default().join(&raw_path)
        };
        if !resolved.is_file() {
            return Err(loglayer_core::CoreError::InvalidData(format!(
                "file not found: {file_path}"
            )));
        }
        let source_path = resolved.clone();
        let compressed = is_gzip_path(&source_path);
        // 工作区目标：已有工作区或源文件父目录；先准备资源，失败不修改状态。
        let target_workspace = state
            .current_workspace_dir()
            .unwrap_or_else(|| source_path.parent().unwrap_or(Path::new(".")).to_path_buf());
        let read_path = if compressed {
            materialize_gzip(&source_path, Some(&target_workspace))?
        } else {
            resolved.clone()
        };
        let generation = state.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let source =
            SourceFile::open(&read_path, &source_path, compressed, requested_encoding, generation)?;
        let json_info = detect_json_lines(source.json_sample_lines(200));
        let bookmarks = state.load_bookmarks(&source_path);
        let mtime_ns = fs::metadata(&source_path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_nanos() as i128)
            .unwrap_or(0);
        #[cfg(unix)]
        let (file_dev, file_ino) = {
            use std::os::unix::fs::MetadataExt;
            fs::metadata(&source_path)
                .map(|m| (m.dev(), m.ino()))
                .unwrap_or((0, 0))
        };
        #[cfg(not(unix))]
        let (file_dev, file_ino) = (0u64, 0u64);
        let last_size = fs::metadata(&source_path).map(|m| m.len()).unwrap_or(0);
        let line_count = source.line_count();
        Ok(Session {
            instance_id: uuid_like(generation),
            source: Arc::new(source),
            source_path,
            compressed,
            json_info,
            layers: Vec::new(),
            layers_json: "[]".into(),
            search_config: None,
            result: Arc::new(PlanResult::all_visible(line_count)),
            time_summaries: empty_time_summary_cache(),
            bookmarks,
            revision: 0,
            sequence: 0,
            generation,
            watch_generation: 0,
            appended_total: 0,
            watch_change: "unchanged".into(),
            last_size,
            last_mtime_ns: mtime_ns,
            file_dev,
            file_ino,
            job_seq: 0,
            active_cancel: None,
            watch_job_seq: 0,
            watch_cancel: None,
        })
    }
}

fn uuid_like(generation: u64) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("sess-{generation}-{nanos:x}")
}

pub fn build_registry() -> Value {
    serde_json::from_str(include_str!("registry.json")).unwrap_or_else(|_| json!([]))
}

pub fn build_widgets() -> Value {
    serde_json::from_str(include_str!("widgets.json")).unwrap_or_else(|_| json!([]))
}
