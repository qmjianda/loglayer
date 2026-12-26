mod state;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State as AxState};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::{SinkExt, StreamExt};
use loglayer_core::compressed::is_gzip_path;
use loglayer_core::encoding::list_encoding_options;
use loglayer_core::json_data::detect_json_lines;
use loglayer_core::layers::{parse_layers, parse_search_config};
use loglayer_core::source::{CoreError, SourceFile};
use serde_json::{json, Map, Value};
use state::{build_registry, build_widgets, AppState, Session};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, UNIX_EPOCH};
use tokio::sync::broadcast;

type App = Arc<AppState>;

fn body_str<'a>(body: &'a Value, key: &str) -> &'a str {
    body.get(key).and_then(Value::as_str).unwrap_or("")
}

fn body_bool(body: &Value, key: &str, default: bool) -> bool {
    body.get(key).and_then(Value::as_bool).unwrap_or(default)
}

fn body_i64(body: &Value, key: &str, default: i64) -> i64 {
    body.get(key)
        .and_then(|v| v.as_i64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
        .unwrap_or(default)
}

fn query_i64(q: &HashMap<String, String>, key: &str, default: i64) -> i64 {
    q.get(key).and_then(|s| s.parse().ok()).unwrap_or(default)
}

fn query_u64(q: &HashMap<String, String>, key: &str, default: u64) -> u64 {
    q.get(key).and_then(|s| s.parse().ok()).unwrap_or(default)
}

fn emit_session_counts(state: &AppState, file_id: &str, session: &Session) {
    state.emit(
        "pipelineFinished",
        vec![
            json!(file_id),
            json!(session.visible_len()),
            json!(session.search_matches.len()),
        ],
    );
    state.emit("operationStatusChanged", vec![json!(file_id), json!("ready"), json!(100)]);
}

async fn ws_handler(ws: WebSocketUpgrade, AxState(state): AxState<App>) -> Response {
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

async fn handle_socket(socket: WebSocket, state: App) {
    let (mut sender, mut receiver) = socket.split();
    let mut rx = state.tx.subscribe();
    let send_task = tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(msg) => {
                    if sender.send(Message::Text(msg.into())).await.is_err() {
                        break;
                    }
                }
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });
    while let Some(Ok(msg)) = receiver.next().await {
        if matches!(msg, Message::Close(_)) {
            break;
        }
    }
    send_task.abort();
}

// ---------------- file operations ----------------

async fn get_platform() -> Json<Value> {
    Json(json!(std::env::consts::OS
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string() + &std::env::consts::OS[1..])
        .unwrap_or_else(|| "Unknown".into())))
}

async fn get_version() -> Json<Value> {
    Json(json!({
        "version": env!("CARGO_PKG_VERSION"),
        "os": std::env::consts::OS,
    }))
}

async fn has_native_dialogs() -> Json<Value> {
    Json(json!(false))
}

async fn get_encodings() -> Json<Value> {
    Json(json!(list_encoding_options()))
}

async fn get_open_files(AxState(state): AxState<App>) -> Json<Value> {
    let ids: Vec<String> = state.sessions.lock().unwrap().keys().cloned().collect();
    Json(json!({ "file_ids": ids }))
}

async fn open_file(AxState(state): AxState<App>, Json(body): Json<Value>) -> Json<Value> {
    let file_id = body_str(&body, "file_id").to_string();
    let file_path = body_str(&body, "file_path").to_string();
    let encoding = body.get("encoding").and_then(Value::as_str);
    if file_id.is_empty() || file_path.is_empty() {
        return Json(json!(false));
    }
    match Session::open(&state, &file_id, &file_path, encoding) {
        Ok(session) => {
            let source_parent = session
                .source_path
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."));
            state.set_workspace_dir(source_parent);
            let payload = session.file_loaded_json();
            let previous = state
                .sessions
                .lock()
                .unwrap()
                .insert(file_id.clone(), Arc::new(std::sync::Mutex::new(session)));
            drop(previous);
            state.emit(
                "fileLoaded",
                vec![json!(file_id), json!(payload)],
            );
            Json(json!(true))
        }
        Err(error) => {
            eprintln!("[OpenFile] failed {file_path}: {error}");
            Json(json!(false))
        }
    }
}

async fn close_file(AxState(state): AxState<App>, Json(body): Json<Value>) -> Json<Value> {
    let file_id = body_str(&body, "file_id");
    state.sessions.lock().unwrap().remove(file_id);
    Json(json!(true))
}

async fn set_file_encoding(AxState(state): AxState<App>, Json(body): Json<Value>) -> Json<Value> {
    let file_id = body_str(&body, "file_id");
    let requested = body.get("encoding").and_then(Value::as_str);
    let Some(session_arc) = state.get_session(file_id) else {
        return Json(json!(false));
    };
    let mut session = match session_arc.lock() {
        Ok(g) => g,
        Err(_) => return Json(json!(false)),
    };
    let result = session.source.reindex_with_encoding(requested);
    if result.is_err() {
        return Json(json!(false));
    }
    session.json_info = detect_json_lines(session.source.json_sample_lines(200));
    // 编码切换后原条件/搜索结果需按新源重新计算
    if session.recompute().is_err() {
        return Json(json!(false));
    }
    let payload = session.file_loaded_json();
    let visible_len = session.visible_len();
    let match_count = session.search_matches.len();
    drop(session);
    state.emit("fileLoaded", vec![json!(file_id), json!(payload)]);
    state.emit(
        "pipelineFinished",
        vec![json!(file_id), json!(visible_len), json!(match_count)],
    );
    Json(json!(true))
}

async fn get_file_info(
    AxState(state): AxState<App>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let file_id = params.get("file_id").map(String::as_str).unwrap_or("");
    let Some(session_arc) = state.get_session(file_id) else {
        return Json(json!({"error": "File not found"}));
    };
    let session = session_arc.lock().unwrap();
    let mut obj = session.metadata_fields();
    obj.insert("path".into(), json!(session.source_path.to_string_lossy()));
    obj.insert("lineCount".into(), json!(session.source.line_count()));
    obj.insert("size".into(), json!(session.source.size));
    Json(Value::Object(obj))
}

async fn ready(AxState(state): AxState<App>) -> Json<Value> {
    let pending: Vec<String> = std::mem::take(&mut *state.pending_cli_paths.lock().unwrap());
    if !pending.is_empty() {
        let mut results = Vec::new();
        for path in pending {
            if Path::new(&path).is_dir() {
                let dir = PathBuf::from(&path);
                *state.workspace_dir.lock().unwrap() = Some(dir.clone());
                state.emit("workspaceOpened", vec![json!(dir.to_string_lossy())]);
                results.push(json!({"path": path, "ok": true, "dir": true}));
                continue;
            }
            let file_id = format!("cli-{}", simple_hash(&path));
            let ok = match Session::open(&state, &file_id, &path, None) {
                Ok(session) => {
                    if let Some(parent) = session.source_path.parent() {
                        state.set_workspace_dir(PathBuf::from(parent));
                    }
                    let payload = session.file_loaded_json();
                    state.sessions.lock().unwrap().insert(
                        file_id.clone(),
                        Arc::new(std::sync::Mutex::new(session)),
                    );
                    state.emit("fileLoaded", vec![json!(file_id), json!(payload)]);
                    true
                }
                Err(_) => false,
            };
            results.push(json!({"path": path, "file_id": file_id, "ok": ok}));
        }
        return Json(json!({"results": results}));
    }
    Json(json!(true))
}

async fn cli_open_paths(AxState(state): AxState<App>, Json(body): Json<Value>) -> Json<Value> {
    let mut paths = Vec::new();
    if let Some(arr) = body.get("paths").and_then(Value::as_array) {
        for item in arr {
            if let Some(s) = item.as_str() {
                if !s.trim().is_empty() {
                    paths.push(s.trim().to_string());
                }
            }
        }
    }
    *state.pending_cli_paths.lock().unwrap() = paths;
    Json(json!({"ok": true, "dispatched": false, "results": []}))
}

// ---------------- directory ----------------

fn expand_tilde(raw: &str) -> PathBuf {
    if raw == "~" || raw.starts_with("~/") {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        let rest = raw.trim_start_matches('~').trim_start_matches('/');
        if rest.is_empty() {
            PathBuf::from(home)
        } else {
            PathBuf::from(home).join(rest)
        }
    } else {
        PathBuf::from(raw)
    }
}

fn list_directory_items(folder_path: &str) -> Vec<Value> {
    let path = expand_tilde(folder_path);
    let path = if path.as_os_str().is_empty() {
        PathBuf::from("/")
    } else {
        path
    };
    let mut items = Vec::new();
    if let Ok(entries) = fs::read_dir(&path) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name == ".loglayer" {
                continue;
            }
            let abs = entry.path();
            let Ok(meta) = entry.metadata() else { continue };
            let is_dir = meta.is_dir();
            items.push(json!({
                "name": name,
                "path": abs.to_string_lossy(),
                "isDir": is_dir,
                "size": if is_dir { 0 } else { meta.len() },
            }));
        }
    }
    items.sort_by(|a, b| {
        let ad = a.get("isDir").and_then(Value::as_bool).unwrap_or(false);
        let bd = b.get("isDir").and_then(Value::as_bool).unwrap_or(false);
        bd.cmp(&ad).then_with(|| {
            a.get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_lowercase()
                .cmp(&b.get("name").and_then(Value::as_str).unwrap_or("").to_lowercase())
        })
    });
    items
}

async fn list_directory_get(Query(params): Query<HashMap<String, String>>) -> Json<Value> {
    let path = params.get("folder_path").map(String::as_str).unwrap_or("");
    Json(json!(list_directory_items(path)))
}

async fn list_directory_post(Json(body): Json<Value>) -> Json<Value> {
    let path = body_str(&body, "path");
    Json(json!({
        "items": list_directory_items(path),
        "path": path,
    }))
}

fn collect_log_files(folder: &Path, out: &mut Vec<Value>) {
    let Ok(entries) = fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name == ".loglayer" {
            continue;
        }
        let path = entry.path();
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_dir() {
            collect_log_files(&path, out);
        } else {
            let lower = name.to_lowercase();
            if lower.ends_with(".log")
                || lower.ends_with(".txt")
                || lower.ends_with(".json")
                || lower.ends_with(".jsonl")
                || lower.ends_with(".csv")
                || lower.ends_with(".md")
                || lower.ends_with(".gz")
                || !name.contains('.')
            {
                out.push(json!({
                    "name": name,
                    "path": path.to_string_lossy(),
                    "size": meta.len(),
                }));
            }
        }
    }
}

async fn list_logs_in_folder(Query(params): Query<HashMap<String, String>>) -> Json<Value> {
    let path = params.get("folder_path").map(String::as_str).unwrap_or("");
    let mut items = Vec::new();
    collect_log_files(&expand_tilde(path), &mut items);
    Json(json!(items))
}

async fn select_files() -> Json<Value> {
    Json(json!([]))
}

async fn select_folder() -> Json<Value> {
    Json(json!(""))
}

// ---------------- workspace storage ----------------

async fn get_workspace_state(
    AxState(state): AxState<App>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<String> {
    let key = params.get("key").map(String::as_str).unwrap_or("");
    let folder = params.get("folder_path").map(String::as_str);
    Json(state.get_workspace_state(key, folder))
}

async fn put_workspace_state(AxState(state): AxState<App>, Json(body): Json<Value>) -> Json<Value> {
    let key = body_str(&body, "key");
    let value = body_str(&body, "value");
    let folder = body.get("folder_path").and_then(Value::as_str);
    Json(json!(state.put_workspace_state(folder, key, value)))
}

async fn get_workspace_files(
    AxState(state): AxState<App>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let folder = params.get("folder_path").map(String::as_str);
    Json(json!(state.get_workspace_files(folder)))
}

async fn put_workspace_files(AxState(state): AxState<App>, Json(body): Json<Value>) -> Json<Value> {
    let folder = body.get("folder_path").and_then(Value::as_str);
    let files = body
        .get("files")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    Json(json!(state.put_workspace_files(folder, files)))
}

async fn remove_workspace_file(AxState(state): AxState<App>, Json(body): Json<Value>) -> Json<Value> {
    let folder = body.get("folder_path").and_then(Value::as_str);
    let path = body_str(&body, "path");
    Json(json!(state.remove_workspace_file(folder, path)))
}

async fn save_workspace_config(AxState(state): AxState<App>, Json(body): Json<Value>) -> Json<Value> {
    let folder = body_str(&body, "folder_path");
    let config = body_str(&body, "config_json");
    Json(json!(state.save_workspace_config(folder, config)))
}

async fn load_workspace_config(
    AxState(state): AxState<App>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<String> {
    let folder = params.get("folder_path").map(String::as_str).unwrap_or("");
    Json(state.load_workspace_config(folder))
}

async fn get_cache_config(AxState(state): AxState<App>) -> Json<Value> {
    let mb = *state.cache_size_mb.lock().unwrap();
    let session_count = state.sessions.lock().unwrap().len();
    Json(json!({
        "cacheSizeMB": mb,
        "totalBytes": 0,
        "fileCount": session_count,
    }))
}

async fn set_cache_config(AxState(state): AxState<App>, Json(body): Json<Value>) -> Json<Value> {
    let size = body_i64(&body, "cache_size_mb", 2048).max(1) as u64;
    *state.cache_size_mb.lock().unwrap() = size;
    Json(json!(true))
}

async fn clear_cache() -> Json<Value> {
    Json(json!(true))
}

async fn get_worker_config(AxState(state): AxState<App>) -> Json<Value> {
    Json(json!({
        "max_workers": *state.max_workers.lock().unwrap(),
        "cpu_count": std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4),
    }))
}

async fn set_worker_config(AxState(state): AxState<App>, Json(body): Json<Value>) -> Json<Value> {
    let value = body_i64(&body, "max_workers", 4).clamp(1, 32) as usize;
    *state.max_workers.lock().unwrap() = value;
    Json(json!(true))
}

// ---------------- pipeline & search ----------------

async fn sync_layers_impl(
    state: &App,
    body: &Value,
) -> Result<bool, CoreError> {
    let file_id = body_str(body, "file_id").to_string();
    let layers_json = body_str(body, "layers_json");
    let search_json = body.get("search_json").and_then(Value::as_str);
    let Some(session_arc) = state.get_session(&file_id) else {
        return Ok(false);
    };
    let layers_value: Value = serde_json::from_str(layers_json)
        .map_err(|e| CoreError::InvalidData(format!("invalid layers_json: {e}")))?;
    let layers = parse_layers(&layers_value)?;
    let search_value = match search_json {
        None | Some("") => None,
        Some(s) => serde_json::from_str::<Value>(s).ok(),
    };
    let search = parse_search_config(search_value.as_ref())?;
    let mut session = match session_arc.lock() {
        Ok(g) => g,
        Err(_) => return Ok(false),
    };
    session.layers = layers;
    session.search_config = search;
    let started = Instant::now();
    session.recompute()?;
    state
        .computed_count
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let visible_len = session.visible_len();
    let match_count = session.search_matches.len();
    let elapsed_ms = started.elapsed().as_millis();
    let _ = elapsed_ms;
    drop(session);
    emit_session_counts(state, &file_id, &session_arc.lock().unwrap());
    let _ = (visible_len, match_count);
    Ok(true)
}

async fn sync_all(AxState(state): AxState<App>, Json(body): Json<Value>) -> Json<Value> {
    match sync_layers_impl(&state, &body).await {
        Ok(ok) => Json(json!(ok)),
        Err(error) => {
            state.emit(
                "operationError",
                vec![json!(body_str(&body, "file_id")), json!("sync"), json!(error.to_string())],
            );
            Json(json!(false))
        }
    }
}

async fn sync_layers(AxState(state): AxState<App>, Json(body): Json<Value>) -> Json<Value> {
    sync_all(AxState(state), Json(body)).await
}

async fn sync_decorations(AxState(state): AxState<App>, Json(body): Json<Value>) -> Json<Value> {
    let file_id = body_str(&body, "file_id").to_string();
    let Some(session_arc) = state.get_session(&file_id) else {
        return Json(json!(false));
    };
    let layers_json = body_str(&body, "layers_json");
    let layers_value: Value = match serde_json::from_str(layers_json) {
        Ok(v) => v,
        Err(_) => return Json(json!(false)),
    };
    let layers = match parse_layers(&layers_value) {
        Ok(l) => l,
        Err(_) => return Json(json!(false)),
    };
    let (visible_len, matches) = {
        let mut session = match session_arc.lock() {
            Ok(g) => g,
            Err(_) => return Json(json!(false)),
        };
        session.layers = layers;
        (session.visible_len(), session.search_matches.len())
    };
    state.emit(
        "pipelineFinished",
        vec![json!(file_id), json!(visible_len), json!(matches)],
    );
    Json(json!(true))
}

async fn search_ripgrep(AxState(state): AxState<App>, Json(body): Json<Value>) -> Json<Value> {
    let file_id = body_str(&body, "file_id").to_string();
    let Some(session_arc) = state.get_session(&file_id) else {
        return Json(json!(false));
    };
    let query = body_str(&body, "query").to_string();
    let mode = body.get("mode").and_then(Value::as_str).unwrap_or("highlight");
    let mut session = match session_arc.lock() {
        Ok(g) => g,
        Err(_) => return Json(json!(false)),
    };
    session.search_config = if query.is_empty() {
        None
    } else {
        Some(loglayer_core::layers::SearchConfig {
            query,
            regex: body_bool(&body, "regex", false),
            case_sensitive: body_bool(&body, "case_sensitive", false),
            whole_word: body_bool(&body, "whole_word", false),
            mode: mode.to_string(),
        })
    };
    if session.recompute().is_err() {
        return Json(json!(false));
    }
    let visible_len = session.visible_len();
    let matches = session.search_matches.len();
    drop(session);
    state.emit(
        "pipelineFinished",
        vec![json!(file_id), json!(visible_len), json!(matches)],
    );
    state.emit("operationStatusChanged", vec![json!(file_id), json!("ready"), json!(100)]);
    Json(json!(true))
}

async fn read_processed_lines(
    AxState(state): AxState<App>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let file_id = params.get("file_id").map(String::as_str).unwrap_or("");
    let Some(session_arc) = state.get_session(file_id) else {
        return Json(json!([]));
    };
    let session = session_arc.lock().unwrap();
    if let Some(sid) = params.get("session_id") {
        if !sid.is_empty() && sid != &session.instance_id {
            return Json(json!({"error": "stale_file_view"}));
        }
    }
    if let Some(rev) = params.get("revision").and_then(|s| s.parse::<u64>().ok()) {
        if rev != session.revision {
            return Json(json!({"error": "stale_file_view"}));
        }
    }
    let start = query_u64(&params, "start_line", 0);
    let count = query_i64(&params, "count", 0).max(0) as usize;
    Json(Value::Array(session.read_visible_lines(start, count)))
}

async fn get_lines_by_indices(AxState(state): AxState<App>, Json(body): Json<Value>) -> Json<Value> {
    let file_id = body_str(&body, "file_id");
    let indices: Vec<u64> = body
        .get("indices")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter_map(|v| v.as_u64()).collect())
        .unwrap_or_default();
    let Some(session_arc) = state.get_session(file_id) else {
        return Json(json!([]));
    };
    let session = session_arc.lock().unwrap();
    Json(Value::Array(session.read_lines_by_indices(&indices)))
}

async fn get_search_match_index(
    AxState(state): AxState<App>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let file_id = params.get("file_id").map(String::as_str).unwrap_or("");
    let rank = query_i64(&params, "rank", -1);
    let value = match state.get_session(file_id) {
        Some(s) => s.lock().unwrap().search_match_rank_to_visual(rank),
        None => -1,
    };
    Json(json!(value))
}

async fn get_nearest_search_rank(
    AxState(state): AxState<App>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let file_id = params.get("file_id").map(String::as_str).unwrap_or("");
    let current = query_i64(&params, "current_index", 0);
    let dir = params.get("direction").map(String::as_str).unwrap_or("next");
    let value = match state.get_session(file_id) {
        Some(s) => s.lock().unwrap().nearest_search_rank(current, dir),
        None => -1,
    };
    Json(json!(value))
}

async fn get_search_matches_range(
    AxState(state): AxState<App>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let file_id = params.get("file_id").map(String::as_str).unwrap_or("");
    let start = query_i64(&params, "start_rank", 0).max(0) as usize;
    let count = query_i64(&params, "count", 0).max(0) as usize;
    let result = match state.get_session(file_id) {
        Some(s) => {
            let session = s.lock().unwrap();
            let end = (start + count).min(session.search_matches.len());
            if start >= end {
                Vec::new()
            } else {
                session.search_matches[start..end].to_vec()
            }
        }
        None => Vec::new(),
    };
    Json(json!(result))
}

async fn get_search_results_page(
    AxState(state): AxState<App>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let file_id = params.get("file_id").map(String::as_str).unwrap_or("");
    let start = query_i64(&params, "start_rank", 0);
    let count = query_i64(&params, "count", 50);
    let rows = match state.get_session(file_id) {
        Some(s) => s.lock().unwrap().search_results_page(start, count),
        None => Vec::new(),
    };
    Json(Value::Array(rows))
}

async fn physical_to_visual_index(
    AxState(state): AxState<App>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let file_id = params.get("file_id").map(String::as_str).unwrap_or("");
    let physical = query_u64(&params, "physical_index", 0);
    let value = match state.get_session(file_id) {
        Some(s) => s.lock().unwrap().physical_to_visual(physical),
        None => physical,
    };
    Json(json!(value))
}

// ---------------- bookmarks ----------------

fn persist_session_bookmarks(state: &AppState, session: &Session) {
    state.save_bookmarks(&session.source_path, &session.bookmarks);
}

async fn toggle_bookmark(AxState(state): AxState<App>, Json(body): Json<Value>) -> Json<Value> {
    let file_id = body_str(&body, "file_id").to_string();
    let line_index = body_i64(&body, "line_index", -1);
    let Some(session_arc) = state.get_session(&file_id) else {
        return Json(json!({}));
    };
    let mut session = session_arc.lock().unwrap();
    let line_count = session.source.line_count();
    if line_index >= 0 && (line_count == 0 || (line_index as u64) < line_count) {
        let idx = line_index as u64;
        if session.bookmarks.contains_key(&idx) {
            session.bookmarks.remove(&idx);
        } else {
            session.bookmarks.insert(idx, String::new());
        }
        persist_session_bookmarks(&state, &session);
    }
    let bookmarks = session.visible_bookmarks_json();
    let visible_len = session.visible_len();
    let matches = session.search_matches.len();
    drop(session);
    state.emit("pipelineFinished", vec![json!(file_id), json!(visible_len), json!(matches)]);
    Json(bookmarks)
}

async fn get_bookmarks(
    AxState(state): AxState<App>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let file_id = params.get("file_id").map(String::as_str).unwrap_or("");
    match state.get_session(file_id) {
        Some(s) => Json(s.lock().unwrap().visible_bookmarks_json()),
        None => Json(json!({})),
    }
}

async fn clear_bookmarks(AxState(state): AxState<App>, Json(body): Json<Value>) -> Json<Value> {
    let file_id = body_str(&body, "file_id").to_string();
    if let Some(session_arc) = state.get_session(&file_id) {
        let mut session = session_arc.lock().unwrap();
        session.bookmarks.clear();
        persist_session_bookmarks(&state, &session);
        let visible_len = session.visible_len();
        let matches = session.search_matches.len();
        drop(session);
        state.emit("pipelineFinished", vec![json!(file_id), json!(visible_len), json!(matches)]);
    }
    Json(json!({}))
}

async fn update_bookmark_comment(
    AxState(state): AxState<App>,
    Json(body): Json<Value>,
) -> Json<Value> {
    let file_id = body_str(&body, "file_id").to_string();
    let line_index = body_i64(&body, "line_index", -1);
    let comment = body_str(&body, "comment").to_string();
    let Some(session_arc) = state.get_session(&file_id) else {
        return Json(json!({}));
    };
    let mut session = session_arc.lock().unwrap();
    if line_index >= 0 {
        if let Some(existing) = session.bookmarks.get_mut(&(line_index as u64)) {
            *existing = comment;
            persist_session_bookmarks(&state, &session);
        }
    }
    let out = session.visible_bookmarks_json();
    drop(session);
    Json(out)
}

async fn get_nearest_bookmark_index(
    AxState(state): AxState<App>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let file_id = params.get("file_id").map(String::as_str).unwrap_or("");
    let current = query_i64(&params, "current_index", 0);
    let dir = params.get("direction").map(String::as_str).unwrap_or("next");
    let value = match state.get_session(file_id) {
        Some(s) => s.lock().unwrap().bookmark_nearest_visual(current, dir),
        None => -1,
    };
    Json(json!(value))
}

// ---------------- watch & stats & export ----------------

async fn check_file_watch(AxState(state): AxState<App>, Json(body): Json<Value>) -> Json<Value> {
    let file_id = body_str(&body, "file_id").to_string();
    let Some(session_arc) = state.get_session(&file_id) else {
        return Json(json!({"error": "File not open"}));
    };
    let mut session = session_arc.lock().unwrap();
    if session.compressed {
        return Json(json!({
            "fileId": file_id,
            "sessionId": session.instance_id,
            "revision": session.revision,
            "sequence": session.sequence,
            "generation": session.watch_generation,
            "appendedTotal": 0,
            "state": "unavailable",
            "change": "unchanged",
            "rawLineCount": session.source.line_count(),
            "lineCount": session.visible_len(),
            "matchCount": session.search_matches.len(),
            "size": session.source.size,
        }));
    }
    let source_path = session.source_path.clone();
    let prev_size = session.last_size;
    let prev_mtime = session.last_mtime_ns;
    let (size, mtime_ns, cur_dev, cur_ino) = match fs::metadata(&source_path) {
        Ok(m) => {
            let mtime = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_nanos() as i128)
                .unwrap_or(0);
            #[cfg(unix)]
            let (dev, ino) = {
                use std::os::unix::fs::MetadataExt;
                (m.dev(), m.ino())
            };
            #[cfg(not(unix))]
            let (dev, ino) = (session.file_dev, session.file_ino);
            (m.len(), mtime, dev, ino)
        }
        Err(_) => {
            let status = json!({
                "fileId": file_id,
                "sessionId": session.instance_id,
                "revision": session.revision,
                "sequence": session.sequence,
                "generation": session.watch_generation,
                "appendedTotal": session.appended_total,
                "state": "unavailable",
                "change": session.watch_change,
                "rawLineCount": session.source.line_count(),
                "lineCount": session.visible_len(),
                "matchCount": session.search_matches.len(),
                "size": session.source.size,
            });
            drop(session);
            state.emit("fileWatchUpdated", vec![status.clone()]);
            return Json(status);
        }
    };
    let changed = size != prev_size || mtime_ns != prev_mtime;
    if changed {
        let generation = session.generation + 1;
        let encoding = session.source.encoding.clone();
        if let Ok(new_source) =
            SourceFile::open(&source_path, &source_path, false, Some(&encoding), generation)
        {
            let old_line_count = session.source.line_count();
            let identity_changed = cur_dev != session.file_dev || cur_ino != session.file_ino;
            let change = if identity_changed {
                "replace"
            } else if size < prev_size {
                "truncate"
            } else if size == prev_size {
                "rewrite"
            } else {
                "append"
            };
            let new_line_count = new_source.line_count();
            session.source = new_source;
            session.json_info = detect_json_lines(session.source.json_sample_lines(200));
            session.generation = generation;
            session.last_size = size;
            session.last_mtime_ns = mtime_ns;
            session.file_dev = cur_dev;
            session.file_ino = cur_ino;
            session.revision += 1;
            session.sequence += 1;
            if change == "append" {
                let added_lines = new_line_count.saturating_sub(old_line_count);
                session.appended_total = session.appended_total + added_lines;
            } else {
                session.watch_generation += 1;
                session.appended_total = 0;
            }
            session.watch_change = change.to_string();
            let _ = session.recompute();
            let status = json!({
                "fileId": file_id,
                "sessionId": session.instance_id,
                "revision": session.revision,
                "sequence": session.sequence,
                "generation": session.watch_generation,
                "appendedTotal": session.appended_total,
                "state": "ready",
                "change": session.watch_change,
                "rawLineCount": session.source.line_count(),
                "lineCount": session.visible_len(),
                "matchCount": session.search_matches.len(),
                "size": session.source.size,
            });
            drop(session);
            state.emit("fileWatchUpdated", vec![status.clone()]);
            return Json(status);
        }
    }
    let status = json!({
        "fileId": file_id,
        "sessionId": session.instance_id,
        "revision": session.revision,
        "sequence": session.sequence,
        "generation": session.watch_generation,
        "appendedTotal": session.appended_total,
        "state": "ready",
        "change": session.watch_change,
        "rawLineCount": session.source.line_count(),
        "lineCount": session.visible_len(),
        "matchCount": session.search_matches.len(),
        "size": session.source.size,
    });
    Json(status)
}

async fn get_log_level_stats(
    AxState(state): AxState<App>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let file_id = params.get("file_id").map(String::as_str).unwrap_or("");
    let Some(session_arc) = state.get_session(file_id) else {
        return Json(json!({}));
    };
    let session = session_arc.lock().unwrap();
    let levels = ["ERROR", "WARN", "INFO", "DEBUG", "TRACE", "FATAL"];
    let mut counts: Map<String, Value> = levels.iter().map(|l| (l.to_string(), json!(0))).collect();
    let re = regex::RegexBuilder::new(r"\b(ERROR|WARN|INFO|DEBUG|TRACE|FATAL)\b")
        .case_insensitive(true)
        .build()
        .unwrap();
    for (_, bytes) in session.source.raw_lines() {
        let text = session.source.decode_line(bytes);
        if let Some(caps) = re.captures(&text) {
            if let Some(m) = caps.get(1) {
                let level = m.as_str().to_uppercase();
                if let Some(v) = counts.get_mut(&level) {
                    if let Some(n) = v.as_u64() {
                        *v = json!(n + 1);
                    }
                }
            }
        }
    }
    Json(Value::Object(counts))
}

fn render_export(session: &Session, format: &str, include_line_numbers: bool, max_lines: usize) -> (String, bool, usize) {
    let total = session.visible_len();
    let count = (total as usize).min(max_lines);
    let lines = session.read_visible_lines(0, count);
    let truncated = (total as usize) > max_lines;
    let mut rows: Vec<(u64, String)> = Vec::new();
    for item in lines {
        if let Some(obj) = item.as_object() {
            let index = obj.get("index").and_then(Value::as_u64).unwrap_or(0);
            let content = obj.get("content").and_then(Value::as_str).unwrap_or("").to_string();
            rows.push((index, content));
        }
    }
    let content = match format {
        "json" => {
            let mut arr = Vec::new();
            for (i, (index, content)) in rows.iter().enumerate() {
                arr.push(json!({
                    "line_number": i + 1,
                    "original_index": index,
                    "content": content,
                }));
            }
            json!({
                "source_file": session.source_path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
                "exported_at": Value::Null,
                "total_lines": rows.len(),
                "lines": arr,
            })
            .to_string()
        }
        "csv" => {
            let mut out = String::new();
            if include_line_numbers {
                out.push_str("line_number,original_index,content\n");
            } else {
                out.push_str("original_index,content\n");
            }
            for (i, (index, content)) in rows.iter().enumerate() {
                let escaped = format!("\"{}\"", content.replace('"', "\"\""));
                if include_line_numbers {
                    out.push_str(&format!("{},{},{}\n", i + 1, index, escaped));
                } else {
                    out.push_str(&format!("{},{}\n", index, escaped));
                }
            }
            out
        }
        _ => {
            let mut out = String::new();
            for (i, (_, content)) in rows.iter().enumerate() {
                if include_line_numbers {
                    out.push_str(&format!("[{}] ", i + 1));
                }
                out.push_str(content);
                out.push('\n');
            }
            out
        }
    };
    (content, truncated, rows.len())
}

async fn export_visible_content(AxState(state): AxState<App>, Json(body): Json<Value>) -> Json<Value> {
    let file_id = body_str(&body, "file_id");
    let format = body.get("format").and_then(Value::as_str).unwrap_or("txt").to_lowercase();
    let include_line_numbers = body_bool(&body, "include_line_numbers", true);
    let Some(session_arc) = state.get_session(file_id) else {
        return Json(json!({"error": "文件未打开"}));
    };
    let session = session_arc.lock().unwrap();
    if !matches!(format.as_str(), "txt" | "json" | "csv") {
        return Json(json!({"error": format!("Unsupported format: {format}")}));
    }
    if session.visible_len() == 0 {
        return Json(json!({"error": "没有可导出的可见行"}));
    }
    let (content, truncated, line_count) = render_export(&session, &format, include_line_numbers, 100000);
    let stem = session
        .source_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "export".into());
    Json(json!({
        "content": content,
        "filename": format!("{stem}_filtered.{format}"),
        "truncated": truncated,
        "lineCount": line_count,
        "format": format,
    }))
}

async fn export_logs(AxState(state): AxState<App>, Json(body): Json<Value>) -> Json<Value> {
    let file_id = body_str(&body, "file_id");
    let output_path = body_str(&body, "output_path");
    let format = body.get("format").and_then(Value::as_str).unwrap_or("txt").to_lowercase();
    let include_line_numbers = body_bool(&body, "include_line_numbers", true);
    let Some(session_arc) = state.get_session(file_id) else {
        return Json(json!({"success": false, "error": "File not found"}));
    };
    let session = session_arc.lock().unwrap();
    let (content, _, _) = render_export(&session, &format, include_line_numbers, usize::MAX);
    match fs::write(output_path, content) {
        Ok(_) => Json(json!({"success": true, "path": output_path})),
        Err(error) => Json(json!({"success": false, "error": error.to_string()})),
    }
}

// ---------------- workspace search ----------------

fn walk_workspace_files(root: &Path, out: &mut Vec<PathBuf>, max_files: usize) {
    if out.len() >= max_files {
        return;
    }
    let Ok(entries) = fs::read_dir(root) else { return };
    for entry in entries.flatten() {
        if out.len() >= max_files {
            return;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name == ".loglayer" || name == ".git" || name == "node_modules" {
            continue;
        }
        let path = entry.path();
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_dir() {
            walk_workspace_files(&path, out, max_files);
        } else if meta.is_file() {
            let lower = name.to_lowercase();
            if lower.ends_with(".log")
                || lower.ends_with(".txt")
                || lower.ends_with(".json")
                || lower.ends_with(".jsonl")
                || lower.ends_with(".csv")
                || lower.ends_with(".md")
                || lower.ends_with(".gz")
                || !name.contains('.')
            {
                out.push(path);
            }
        }
    }
}

async fn search_workspace(Json(body): Json<Value>) -> Json<Value> {
    let root = body_str(&body, "root").to_string();
    let query = body_str(&body, "query").to_string();
    let regex = body_bool(&body, "regex", false);
    let case_sensitive = body_bool(&body, "case_sensitive", false);
    let whole_word = body_bool(&body, "whole_word", false);
    let max_results = body_i64(&body, "max_results", 1000).clamp(1, 5000) as usize;
    let started = Instant::now();
    if root.is_empty() || !Path::new(&root).is_dir() {
        return Json(json!({"error": "工作区目录不存在"}));
    }
    if query.is_empty() {
        return Json(json!({"root": root, "query": query, "files": [], "total": 0, "truncated": false}));
    }
    let matcher = match loglayer_core::search::LineMatcher::compile(
        &query,
        regex,
        case_sensitive,
        whole_word,
        false,
    ) {
        Ok(m) => m,
        Err(e) => {
            return Json(json!({
                "root": root, "query": query, "files": [], "total": 0,
                "truncated": false,
                "error": format!("工作区搜索失败: {e}"),
                "durationMs": started.elapsed().as_millis() as i64,
            }));
        }
    };
    let mut paths = Vec::new();
    walk_workspace_files(Path::new(&root), &mut paths, 2000);
    let mut files = Vec::new();
    let mut total = 0usize;
    let mut truncated = false;
    let mut generation = 0u64;
    for path in paths {
        if total >= max_results {
            truncated = true;
            break;
        }
        generation += 1;
        let Ok(source) = SourceFile::open(&path, &path, is_gzip_path(&path), None, generation) else {
            continue;
        };
        let mut matches = Vec::new();
        let ascii_compatible = source.index.line_break.len() == 1;
        for (idx, bytes) in source.raw_lines() {
            if total >= max_results {
                truncated = true;
                break;
            }
            let matched = if ascii_compatible {
                matcher.matches_bytes(bytes, true)
            } else {
                matcher.matches_text(&source.decode_line(bytes))
            };
            if matched {
                let content = source.decode_line(bytes);
                matches.push(json!({"line": idx + 1, "content": content}));
                total += 1;
            }
        }
        if !matches.is_empty() {
            files.push(json!({
                "path": path.to_string_lossy(),
                "name": path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
                "matches": matches,
            }));
        }
    }
    Json(json!({
        "root": root,
        "query": query,
        "files": files,
        "total": total,
        "truncated": truncated,
        "durationMs": started.elapsed().as_millis() as i64,
    }))
}

// ---------------- registry / widgets / diagnostics ----------------

async fn get_layer_registry() -> Json<Value> {
    Json(build_registry())
}

async fn get_ui_widgets() -> Json<Value> {
    Json(build_widgets())
}

async fn get_widget_data(Query(params): Query<HashMap<String, String>>) -> Json<Value> {
    let type_id = params.get("type_id").map(String::as_str).unwrap_or("");
    if type_id == "demo.basics:system-stats" {
        let cpu = 12.0;
        let mem = 42.0;
        return Json(json!({
            "text": format!("CPU: {cpu}% | MEM: {mem}%"),
            "color": "rgb(59, 130, 246)",
            "tooltip": "System resources usage\nCPU: 12%\nMemory: 42%",
        }));
    }
    Json(json!({}))
}

async fn reload_plugins() -> Json<Value> {
    Json(json!(true))
}

async fn diagnostics(AxState(state): AxState<App>) -> Json<Value> {
    let computed = state.computed_count.load(std::sync::atomic::Ordering::Relaxed);
    let mut sessions = Map::new();
    let sessions_snapshot: Vec<(String, Arc<std::sync::Mutex<Session>>)> = state
        .sessions
        .lock()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    for (fid, arc) in sessions_snapshot {
        let session = arc.lock().unwrap();
        sessions.insert(
            fid,
            json!({
                "path": session.source_path.to_string_lossy(),
                "timing": {},
                "matches": session.search_matches.len(),
                "visible": if session.visible_indices.is_some() { json!(session.visible_len()) } else { Value::Null },
            }),
        );
    }
    Json(json!({
        "cache_stats": {
            "pipeline": {"memory_hit": 0, "sqlite_hit": 0, "computed": computed},
            "search": {"memory_hit": 0, "sqlite_hit": 0, "computed": computed},
        },
        "stats_cache": {},
        "sessions": sessions,
    }))
}

fn simple_hash(text: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in text.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

async fn serve_fallback() -> Response {
    (StatusCode::NOT_FOUND, "Not Found").into_response()
}

#[tokio::main]
async fn main() {
    let mut port: u16 = 12345;
    let mut host = String::from("127.0.0.1");
    let mut no_browser = false;
    let mut paths: Vec<String> = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--port" | "-p" => {
                if let Some(value) = args.next() {
                    if let Ok(parsed) = value.parse::<u16>() {
                        port = parsed;
                    }
                }
            }
            "--host" => {
                if let Some(value) = args.next() {
                    host = value;
                }
            }
            "--no-browser" => no_browser = true,
            "--version" => {
                println!("{}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "--help" | "-h" => {
                println!("Usage: loglayer [--port PORT] [--host HOST] [--no-browser] [paths...]");
                return;
            }
            _ if arg.starts_with("--") => {}
            _ => paths.push(arg),
        }
    }
    let state = Arc::new(AppState::new());
    if !paths.is_empty() {
        *state.pending_cli_paths.lock().unwrap() = paths.clone();
    }
    let mut web_dir = std::env::var("LOGLAYER_WEB_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            if PathBuf::from("dist/index.html").exists() {
                PathBuf::from("dist")
            } else {
                PathBuf::from("frontend/dist")
            }
        });
    if !web_dir.exists() {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                for name in ["www", "dist"] {
                    let candidate = dir.join(name);
                    if candidate.exists() {
                        web_dir = candidate;
                        break;
                    }
                }
            }
        }
    }
    let api = Router::new()
        .route("/ws", get(ws_handler))
        .route("/api/platform", get(get_platform))
        .route("/api/version", get(get_version))
        .route("/api/has_native_dialogs", get(has_native_dialogs))
        .route("/api/encodings", get(get_encodings))
        .route("/api/open_file", post(open_file))
        .route("/api/close_file", post(close_file))
        .route("/api/open_files", get(get_open_files))
        .route("/api/set_file_encoding", post(set_file_encoding))
        .route("/api/file_info", get(get_file_info))
        .route("/api/list_logs_in_folder", get(list_logs_in_folder))
        .route("/api/list_directory", get(list_directory_get).post(list_directory_post))
        .route("/api/select_files", get(select_files))
        .route("/api/select_folder", get(select_folder))
        .route("/api/workspace/state", get(get_workspace_state).put(put_workspace_state))
        .route("/api/workspace/files", get(get_workspace_files).put(put_workspace_files))
        .route("/api/workspace/files/remove", post(remove_workspace_file))
        .route("/api/save_workspace_config", post(save_workspace_config))
        .route("/api/load_workspace_config", get(load_workspace_config))
        .route("/api/cache_config", get(get_cache_config).post(set_cache_config))
        .route("/api/cache/clear", post(clear_cache))
        .route("/api/worker_config", get(get_worker_config).post(set_worker_config))
        .route("/api/sync_all", post(sync_all))
        .route("/api/sync_layers", post(sync_layers))
        .route("/api/sync_decorations", post(sync_decorations))
        .route("/api/search_ripgrep", post(search_ripgrep))
        .route("/api/read_processed_lines", get(read_processed_lines))
        .route("/api/get_lines_by_indices", post(get_lines_by_indices))
        .route("/api/get_search_match_index", get(get_search_match_index))
        .route("/api/get_nearest_search_rank", get(get_nearest_search_rank))
        .route("/api/get_search_matches_range", get(get_search_matches_range))
        .route("/api/get_search_results_page", get(get_search_results_page))
        .route("/api/physical_to_visual_index", get(physical_to_visual_index))
        .route("/api/toggle_bookmark", post(toggle_bookmark))
        .route("/api/get_bookmarks", get(get_bookmarks))
        .route("/api/clear_bookmarks", post(clear_bookmarks))
        .route("/api/update_bookmark_comment", post(update_bookmark_comment))
        .route("/api/get_nearest_bookmark_index", get(get_nearest_bookmark_index))
        .route("/api/check_file_watch", post(check_file_watch))
        .route("/api/log_level_stats", get(get_log_level_stats))
        .route("/api/export_visible_content", post(export_visible_content))
        .route("/api/export_logs", post(export_logs))
        .route("/api/search_workspace", post(search_workspace))
        .route("/api/get_layer_registry", get(get_layer_registry))
        .route("/api/get_ui_widgets", get(get_ui_widgets))
        .route("/api/get_widget_data", get(get_widget_data))
        .route("/api/reload_plugins", post(reload_plugins))
        .route("/api/diagnostics", get(diagnostics))
        .route("/api/ready", post(ready))
        .route("/api/cli/open_paths", post(cli_open_paths))
        .with_state(state.clone())
        .layer(tower_http::cors::CorsLayer::permissive());
    let app = if web_dir.exists() {
        let index = web_dir.join("index.html");
        let serve_dir = tower_http::services::ServeDir::new(&web_dir)
            .not_found_service(tower_http::services::ServeFile::new(&index));
        api.fallback_service(serve_dir)
    } else {
        api.fallback(serve_fallback)
    };
    let addr = format!("{host}:{port}");
    let listener = match tokio::net::TcpListener::bind(&addr).await {
        Ok(l) => l,
        Err(err) => {
            eprintln!("[LogLayer] failed to bind {addr}: {err}");
            std::process::exit(1);
        }
    };
    let url_host = if host == "0.0.0.0" { "127.0.0.1" } else { host.as_str() };
    eprintln!("[LogLayer] native host listening on http://{url_host}:{port}");
    if !no_browser {
        let url = format!("http://{url_host}:{port}");
        #[cfg(target_os = "windows")]
        let _ = std::process::Command::new("cmd").args(["/C", "start", "", &url]).spawn();
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("open").arg(&url).spawn();
        #[cfg(all(unix, not(target_os = "macos")))]
        let _ = std::process::Command::new("xdg-open").arg(&url).spawn();
    }
    axum::serve(listener, app).await.expect("server");
}
