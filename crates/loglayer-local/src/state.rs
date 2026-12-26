//! 本地主机状态：会话、工作区文档、书签与派生结果（单写者语义）。

use loglayer_core::compressed::{is_gzip_path, materialize_gzip};
use loglayer_core::json_data::{detect_json_lines, JsonLinesInfo};
use loglayer_core::layers::{
    compute_base_visible, compute_search_matches, transform_content, LayerSpec, SearchConfig,
};
use loglayer_core::source::SourceFile;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;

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
    pub source: SourceFile,
    pub source_path: PathBuf,
    pub compressed: bool,
    pub json_info: JsonLinesInfo,
    pub layers: Vec<LayerSpec>,
    pub search_config: Option<SearchConfig>,
    pub search_matches: Vec<u64>,
    pub base_visible: Option<Vec<u64>>,
    pub visible_indices: Option<Vec<u64>>,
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

    pub fn visible_len(&self) -> u64 {
        match &self.visible_indices {
            Some(v) => v.len() as u64,
            None => self.source.line_count(),
        }
    }

    pub fn physical_to_visual(&self, physical: u64) -> u64 {
        let Some(visible) = &self.visible_indices else {
            return physical;
        };
        if visible.is_empty() {
            return 0;
        }
        match visible.binary_search(&physical) {
            Ok(i) => i as u64,
            Err(i) => {
                if i > 0 {
                    (i - 1) as u64
                } else {
                    0
                }
            }
        }
    }

    pub fn recompute(&mut self) -> Result<(), loglayer_core::CoreError> {
        let base = compute_base_visible(&self.source, &self.layers)?;
        let matches = match &self.search_config {
            Some(cfg) if !cfg.query.is_empty() => compute_search_matches(&self.source, cfg)?,
            _ => Vec::new(),
        };
        self.base_visible = base;
        self.search_matches = matches;
        self.apply_search_filter();
        Ok(())
    }

    pub fn apply_search_filter(&mut self) {
        let base = self.base_visible.clone();
        let config = self.search_config.as_ref();
        if let Some(cfg) = config {
            if cfg.mode == "filter" && !cfg.query.is_empty() {
                let matches = &self.search_matches;
                let visible = match &base {
                    Some(v) => v
                        .iter()
                        .copied()
                        .filter(|idx| matches.binary_search(idx).is_ok())
                        .collect::<Vec<_>>(),
                    None => matches.clone(),
                };
                self.search_matches = visible.clone();
                self.visible_indices = Some(visible);
                return;
            }
        }
        self.visible_indices = base;
    }

    pub fn search_match_rank_to_visual(&self, rank: i64) -> i64 {
        if rank < 0 || rank as usize >= self.search_matches.len() {
            return -1;
        }
        self.physical_to_visual(self.search_matches[rank as usize]) as i64
    }

    pub fn nearest_search_rank(&self, current_index: i64, direction: &str) -> i64 {
        if self.search_matches.is_empty() {
            return -1;
        }
        let current_physical: i64 = match &self.visible_indices {
            Some(v) if current_index >= 0 && (current_index as usize) < v.len() => {
                v[current_index as usize] as i64
            }
            _ => current_index,
        };
        let matches: Vec<i64> = self.search_matches.iter().map(|&x| x as i64).collect();
        let rank = matches.partition_point(|&m| m <= current_physical);
        if direction == "next" {
            if rank < matches.len() {
                rank as i64
            } else {
                0
            }
        } else {
            let mut target = rank as isize - 1;
            if target >= 0 && matches[target as usize] == current_physical {
                target -= 1;
            }
            if target >= 0 {
                target as i64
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
        let need_transform = self
            .layers
            .iter()
            .any(|l| l.enabled && matches!(l.kind.as_str(), "TRANSFORM" | "REPLACE" | "demo.basics:anonymize"));
        let mut out: Vec<Value> = Vec::with_capacity(expected);
        if self.visible_indices.is_none() {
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
            let visible = self.visible_indices.as_ref().unwrap();
            for visual in start..end {
                let physical = visible[visual as usize];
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
        let start = start_rank.max(0) as usize;
        let limit = count.clamp(1, 200) as usize;
        let end = (start + limit).min(self.search_matches.len());
        let mut rows = Vec::new();
        for rank in start..end {
            let physical = self.search_matches[rank];
            let (visual, hidden) = match &self.visible_indices {
                None => (physical as i64, false),
                Some(visible) => match visible.binary_search(&physical) {
                    Ok(pos) => (pos as i64, false),
                    Err(_) => (-1, true),
                },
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
        let current_physical: i64 = match &self.visible_indices {
            Some(v) if current_index >= 0 && (current_index as usize) < v.len() => {
                v[current_index as usize] as i64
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
    pub tx: broadcast::Sender<String>,
    pub pending_cli_paths: Mutex<Vec<String>>,
    pub generation: AtomicU64,
    pub computed_count: AtomicU64,
}

impl AppState {
    pub fn new() -> Self {
        let (tx, _rx) = broadcast::channel(256);
        Self {
            sessions: Mutex::new(HashMap::new()),
            workspace_dir: Mutex::new(None),
            workspaces: Mutex::new(HashMap::new()),
            cache_size_mb: Mutex::new(2048),
            max_workers: Mutex::new(4),
            tx,
            pending_cli_paths: Mutex::new(Vec::new()),
            generation: AtomicU64::new(0),
            computed_count: AtomicU64::new(0),
        }
    }

    pub fn emit(&self, signal: &str, args: Vec<Value>) {
        let msg = json!({"signal": signal, "args": args}).to_string();
        let _ = self.tx.send(msg);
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
        WorkspaceDoc { version: 2, kv: BTreeMap::new(), files: Vec::new() }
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
        self.with_workspace(folder_path, |doc, _| doc.kv.get(key).cloned().unwrap_or_default())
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
        self.with_workspace(folder_path, |doc, _| doc.files.clone()).unwrap_or_default()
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
                    if let Some(path) = obj.get("path").and_then(Value::as_str).map(|s| s.to_string()) {
                        obj.insert(
                            "path".into(),
                            json!(to_stored_path(&root, &path)),
                        );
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
            let before = doc.files.len();
            doc.files.retain(|entry| {
                let p = entry.get("path").and_then(Value::as_str).unwrap_or("");
                p != path && p != stored
            });
            doc.files.len() != before || true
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
        let Some(obj) = config.as_object() else { return false };
        let files = obj.get("files").and_then(Value::as_array).cloned().unwrap_or_default();
        let stored: Vec<Value> = files
            .into_iter()
            .map(|mut entry| {
                if let Some(eobj) = entry.as_object_mut() {
                    if let Some(path) = eobj.get("path").and_then(Value::as_str).map(|s| s.to_string()) {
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
            let active = doc.kv.get("activeFilePath").cloned().filter(|s| !s.is_empty());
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
            return Err(loglayer_core::CoreError::InvalidData(format!("file not found: {file_path}")));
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
        let source = SourceFile::open(&read_path, &source_path, compressed, requested_encoding, generation)?;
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
        Ok(Session {
            instance_id: uuid_like(generation),
            source,
            source_path,
            compressed,
            json_info,
            layers: Vec::new(),
            search_config: None,
            search_matches: Vec::new(),
            base_visible: None,
            visible_indices: None,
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
