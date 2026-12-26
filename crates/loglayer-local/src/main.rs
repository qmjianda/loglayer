mod access;
mod cache;
mod plan_service;
mod state;
mod watch;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State as AxState};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::middleware::{self, Next};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::{SinkExt, StreamExt};
use loglayer_core::cancel::CancelToken;
use loglayer_core::compressed::is_gzip_path;
use loglayer_core::encoding::list_encoding_options;
use loglayer_core::json_data::detect_json_lines;
use loglayer_core::layers::{parse_layers, parse_search_config, SearchConfig};
use loglayer_core::plan::compute_plan;
use loglayer_core::source::{CoreError, SourceFile};
use access::{url_with_token, AccessPolicy};
use plan_service::{apply_plan_request, emit_counts, take_session};
use serde_json::{json, Map, Value};
use state::{build_registry, build_widgets, AppState, Session};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;
use tokio::sync::broadcast;

type App = Arc<AppState>;

#[cfg(feature = "embed-frontend")]
mod embedded {
    include!(concat!(env!("OUT_DIR"), "/embedded_assets.rs"));

    pub fn lookup(path: &str) -> Option<(&'static [u8], &'static str)> {
        let rel = path.trim_start_matches('/');
        let rel = if rel.is_empty() { "index.html" } else { rel };
        EMBEDDED_FILES
            .iter()
            .find(|(name, _, _)| *name == rel)
            .map(|(_, bytes, mime)| (*bytes, *mime))
    }
}

async fn access_middleware(
    AxState(state): AxState<App>,
    request: axum::extract::Request,
    next: Next,
) -> Response {
    let policy = state.access_policy();
    let path = request.uri().path().to_string();
    if path.starts_with("/api/") && path != "/api/version" {
        if policy.token.is_some() {
            let header = request
                .headers()
                .get(axum::http::header::AUTHORIZATION)
                .and_then(|value| value.to_str().ok())
                .unwrap_or("");
            let mut parts = header.splitn(2, ' ');
            let scheme = parts.next().unwrap_or("");
            let credential = parts.next().unwrap_or("").trim();
            if !scheme.eq_ignore_ascii_case("bearer") || !policy.token_matches(Some(credential)) {
                return (
                    StatusCode::UNAUTHORIZED,
                    [(axum::http::header::WWW_AUTHENTICATE, "Bearer")],
                    Json(json!({"detail": "Unauthorized"})),
                )
                    .into_response();
            }
        }
        if policy.is_read_only_blocked(request.method().as_str(), &path) {
            return (StatusCode::FORBIDDEN, Json(json!({"detail": "Read-only mode"}))).into_response();
        }
    }
    next.run(request).await
}

fn forbidden_path() -> Response {
    (
        StatusCode::FORBIDDEN,
        Json(json!({"detail": "Path is outside allowed roots"})),
    )
        .into_response()
}

fn ensure_path_allowed(state: &AppState, path: &str) -> Option<Response> {
    if state.path_allowed(path) {
        None
    } else {
        Some(forbidden_path())
    }
}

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


async fn ws_handler(
    ws: WebSocketUpgrade,
    AxState(state): AxState<App>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let policy = state.access_policy();
    if policy.token.is_some() && !policy.token_matches(params.get("token").map(String::as_str)) {
        return (StatusCode::UNAUTHORIZED, Json(json!({"detail": "Unauthorized"}))).into_response();
    }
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

async fn open_file(AxState(state): AxState<App>, Json(body): Json<Value>) -> Response {
    let file_id = body_str(&body, "file_id").to_string();
    let file_path = body_str(&body, "file_path").to_string();
    let encoding = body.get("encoding").and_then(Value::as_str);
    if file_id.is_empty() || file_path.is_empty() {
        return Json(json!(false)).into_response();
    }
    if let Some(response) = ensure_path_allowed(&state, &file_path) {
        return response;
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
            Json(json!(true)).into_response()
        }
        Err(error) => {
            eprintln!("[OpenFile] failed {file_path}: {error}");
            Json(json!(false)).into_response()
        }
    }
}

async fn close_file(AxState(state): AxState<App>, Json(body): Json<Value>) -> Json<Value> {
    let file_id = body_str(&body, "file_id");
    let _ = take_session(&state, file_id);
    Json(json!(true))
}

async fn set_file_encoding(
    AxState(state): AxState<App>,
    Json(body): Json<Value>,
) -> Json<Value> {
    let file_id = body_str(&body, "file_id").to_string();
    let requested = body
        .get("encoding")
        .and_then(Value::as_str)
        .map(|s| s.to_string());
    let Some(session_arc) = state.get_session(&file_id) else {
        return Json(json!(false));
    };
    let (job_seq, cancel, source, layers, search, generation) = {
        let mut session = session_arc.lock().unwrap();
        session.job_seq += 1;
        let job_seq = session.job_seq;
        let token = CancelToken::new();
        if let Some(previous) = session.active_cancel.replace(token.clone()) {
            previous.cancel();
        }
        // 编码切换使旧 watch/查询任务失效
        session.watch_job_seq += 1;
        if let Some(previous) = session.watch_cancel.take() {
            previous.cancel();
        }
        (
            job_seq,
            token,
            session.source.clone(),
            session.layers.clone(),
            session.search_config.clone(),
            session.generation,
        )
    };
    let new_generation = state.generation.fetch_add(1, Ordering::SeqCst) + 1;
    let source_for_job = source.clone();
    let requested_for_job = requested.clone();
    let layers_for_job = layers.clone();
    let search_for_job = search.clone();
    let cancel_for_job = cancel.clone();
    let computed = match tokio::task::spawn_blocking(move || {
        let new_source = SourceFile::open(
            &source_for_job.path,
            &source_for_job.source_path,
            source_for_job.compressed,
            requested_for_job.as_deref(),
            new_generation,
        )?;
        let plan = compute_plan(
            &new_source,
            &layers_for_job,
            search_for_job.as_ref(),
            Some(&cancel_for_job),
        )?;
        let json_info = detect_json_lines(new_source.json_sample_lines(200));
        Ok::<_, CoreError>((new_source, plan, json_info))
    })
    .await
    {
        Ok(result) => result,
        Err(error) => {
            eprintln!("[Encoding] job failed: {error}");
            return Json(json!(false));
        }
    };
    let (new_source, plan, json_info) = match computed {
        Ok(value) => value,
        Err(CoreError::Cancelled) => return Json(json!(false)),
        Err(error) => {
            eprintln!("[Encoding] failed for {file_id}: {error}");
            return Json(json!(false));
        }
    };
    let sessions_guard = state.sessions.lock().unwrap();
    let current = sessions_guard
        .get(&file_id)
        .map(|current| Arc::ptr_eq(current, &session_arc))
        .unwrap_or(false);
    if !current {
        return Json(json!(false));
    }
    let mut session = session_arc.lock().unwrap();
    if session.job_seq != job_seq || session.generation != generation {
        return Json(json!(false));
    }
    session.source = Arc::new(new_source);
    session.json_info = json_info;
    session.result = Arc::new(plan);
    session.time_summaries = loglayer_core::time_index::empty_time_summary_cache();
    session.generation = new_generation;
    session.revision += 1;
    session.sequence += 1;
    session.active_cancel = None;
    let payload = session.file_loaded_json();
    let visible_len = session.visible_len();
    let match_count = session.match_len();
    drop(session);
    state.emit("fileLoaded", vec![json!(file_id), json!(payload)]);
    emit_counts(&state, &file_id, visible_len, match_count);
    drop(sessions_guard);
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

async fn list_directory_get(
    AxState(state): AxState<App>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let path = params.get("folder_path").map(String::as_str).unwrap_or("");
    if let Some(response) = ensure_path_allowed(&state, path) {
        return response;
    }
    Json(json!(list_directory_items(path))).into_response()
}

async fn list_directory_post(
    AxState(state): AxState<App>,
    Json(body): Json<Value>,
) -> Response {
    let path = body_str(&body, "path");
    if let Some(response) = ensure_path_allowed(&state, path) {
        return response;
    }
    Json(json!({
        "items": list_directory_items(path),
        "path": path,
    }))
    .into_response()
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

async fn list_logs_in_folder(
    AxState(state): AxState<App>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let path = params.get("folder_path").map(String::as_str).unwrap_or("");
    if let Some(response) = ensure_path_allowed(&state, path) {
        return response;
    }
    let mut items = Vec::new();
    collect_log_files(&expand_tilde(path), &mut items);
    Json(json!(items)).into_response()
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
) -> Response {
    let key = params.get("key").map(String::as_str).unwrap_or("");
    let folder = params.get("folder_path").map(String::as_str).unwrap_or("");
    if !folder.is_empty() {
        if let Some(response) = ensure_path_allowed(&state, folder) {
            return response;
        }
    }
    Json(state.get_workspace_state(key, params.get("folder_path").map(String::as_str)))
        .into_response()
}

async fn put_workspace_state(AxState(state): AxState<App>, Json(body): Json<Value>) -> Response {
    let key = body_str(&body, "key");
    let value = body_str(&body, "value");
    let folder_raw = body.get("folder_path").and_then(Value::as_str);
    if let Some(folder) = folder_raw.filter(|f| !f.is_empty()) {
        if let Some(response) = ensure_path_allowed(&state, folder) {
            return response;
        }
    }
    Json(json!(state.put_workspace_state(folder_raw, key, value))).into_response()
}

async fn get_workspace_files(
    AxState(state): AxState<App>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let folder_raw = params.get("folder_path").map(String::as_str);
    if let Some(folder) = folder_raw.filter(|f| !f.is_empty()) {
        if let Some(response) = ensure_path_allowed(&state, folder) {
            return response;
        }
    }
    Json(state.get_workspace_files(folder_raw)).into_response()
}

async fn put_workspace_files(AxState(state): AxState<App>, Json(body): Json<Value>) -> Response {
    let folder_raw = body.get("folder_path").and_then(Value::as_str);
    if let Some(folder) = folder_raw.filter(|f| !f.is_empty()) {
        if let Some(response) = ensure_path_allowed(&state, folder) {
            return response;
        }
    }
    let files = body
        .get("files")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    Json(json!(state.put_workspace_files(folder_raw, files))).into_response()
}

async fn remove_workspace_file(
    AxState(state): AxState<App>,
    Json(body): Json<Value>,
) -> Response {
    let folder_raw = body.get("folder_path").and_then(Value::as_str);
    if let Some(folder) = folder_raw.filter(|f| !f.is_empty()) {
        if let Some(response) = ensure_path_allowed(&state, folder) {
            return response;
        }
    }
    let path = body_str(&body, "path");
    Json(json!(state.remove_workspace_file(folder_raw, path))).into_response()
}

async fn save_workspace_config(
    AxState(state): AxState<App>,
    Json(body): Json<Value>,
) -> Response {
    let folder = body_str(&body, "folder_path");
    if let Some(response) = ensure_path_allowed(&state, folder) {
        return response;
    }
    let config = body_str(&body, "config_json");
    Json(json!(state.save_workspace_config(folder, config))).into_response()
}

async fn load_workspace_config(
    AxState(state): AxState<App>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let folder = params.get("folder_path").map(String::as_str).unwrap_or("");
    if let Some(response) = ensure_path_allowed(&state, folder) {
        return response;
    }
    Json(state.load_workspace_config(folder)).into_response()
}

async fn get_cache_config(AxState(state): AxState<App>) -> Json<Value> {
    let mb = *state.cache_size_mb.lock().unwrap();
    let session_count = state.sessions.lock().unwrap().len();
    let stats = state.plan_cache.lock().unwrap().stats();
    Json(json!({
        "cacheSizeMB": mb,
        "totalBytes": stats.used_bytes,
        "fileCount": session_count,
        "entries": stats.entries,
        "hits": stats.hits,
        "misses": stats.misses,
        "evictions": stats.evictions,
    }))
}

async fn set_cache_config(AxState(state): AxState<App>, Json(body): Json<Value>) -> Json<Value> {
    let size = body_i64(&body, "cache_size_mb", 2048).max(1) as u64;
    *state.cache_size_mb.lock().unwrap() = size;
    state
        .plan_cache
        .lock()
        .unwrap()
        .set_capacity_bytes(size * 1024 * 1024);
    Json(json!(true))
}

async fn clear_cache(AxState(state): AxState<App>) -> Json<Value> {
    state.plan_cache.lock().unwrap().clear();
    let sessions: Vec<Arc<std::sync::Mutex<Session>>> = state
        .sessions
        .lock()
        .unwrap()
        .values()
        .cloned()
        .collect();
    for session in sessions {
        if let Ok(mut guard) = session.lock() {
            guard.time_summaries =
                loglayer_core::time_index::empty_time_summary_cache();
        }
    }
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

async fn sync_layers_impl(state: &App, body: &Value) -> Result<bool, CoreError> {
    let file_id = body_str(body, "file_id").to_string();
    let layers_json = body_str(body, "layers_json").to_string();
    let search_raw = body.get("search_json").and_then(Value::as_str);
    let layers_value: Value = serde_json::from_str(&layers_json)
        .map_err(|e| CoreError::InvalidData(format!("invalid layers_json: {e}")))?;
    let layers = parse_layers(&layers_value)?;
    let search_value = match search_raw {
        None | Some("") => None,
        Some(text) => Some(
            serde_json::from_str::<Value>(text)
                .map_err(|e| CoreError::InvalidData(format!("invalid search_json: {e}")))?,
        ),
    };
    let search = parse_search_config(search_value.as_ref())?;
    let search_cache_key = search_raw.unwrap_or("null").to_string();
    apply_plan_request(
        state,
        &file_id,
        layers,
        layers_json,
        search,
        search_cache_key,
    )
    .await
}

async fn sync_all(AxState(state): AxState<App>, Json(body): Json<Value>) -> Json<Value> {
    match sync_layers_impl(&state, &body).await {
        Ok(ok) => Json(json!(ok)),
        Err(error) => {
            if !matches!(error, CoreError::Cancelled) {
                state.emit(
                    "operationError",
                    vec![
                        json!(body_str(&body, "file_id")),
                        json!("sync"),
                        json!(error.to_string()),
                    ],
                );
            }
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
        session.layers_json = layers_json.to_string();
        (session.visible_len(), session.match_len())
    };
    emit_counts(&state, &file_id, visible_len, matches);
    Json(json!(true))
}

async fn search_ripgrep(AxState(state): AxState<App>, Json(body): Json<Value>) -> Json<Value> {
    let file_id = body_str(&body, "file_id").to_string();
    let Some(session_arc) = state.get_session(&file_id) else {
        return Json(json!(false));
    };
    let (layers, layers_json) = {
        let session = match session_arc.lock() {
            Ok(g) => g,
            Err(_) => return Json(json!(false)),
        };
        (session.layers.clone(), session.layers_json.clone())
    };
    let query = body_str(&body, "query").to_string();
    let mode = body.get("mode").and_then(Value::as_str).unwrap_or("highlight");
    let regex = body_bool(&body, "regex", false);
    let case_sensitive = body_bool(&body, "case_sensitive", false);
    let whole_word = body_bool(&body, "whole_word", false);
    let search = if query.is_empty() {
        None
    } else {
        Some(SearchConfig {
            query: query.clone(),
            regex,
            case_sensitive,
            whole_word,
            mode: mode.to_string(),
        })
    };
    let search_key = format!(
        "q={query}|re={regex}|cs={case_sensitive}|ww={whole_word}|m={mode}"
    );
    match apply_plan_request(
        &state,
        &file_id,
        layers,
        layers_json,
        search,
        search_key,
    )
    .await
    {
        Ok(ok) => Json(json!(ok)),
        Err(error) => {
            if !matches!(error, CoreError::Cancelled) {
                state.emit(
                    "operationError",
                    vec![json!(file_id), json!("search"), json!(error.to_string())],
                );
            }
            Json(json!(false))
        }
    }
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
    let start = query_i64(&params, "start_rank", 0).max(0) as u64;
    let count = query_i64(&params, "count", 0).max(0) as usize;
    let result = match state.get_session(file_id) {
        Some(s) => {
            let session = s.lock().unwrap();
            session
                .result
                .matches
                .iter()
                .skip(start as usize)
                .take(count)
                .collect::<Vec<u64>>()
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
    let matches = session.match_len();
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
        let matches = session.match_len();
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
    let snapshot = {
        let session = session_arc.lock().unwrap();
        if session.compressed {
            let mut value = watch::status_json(&file_id, &session, "unavailable");
            if let Some(obj) = value.as_object_mut() {
                obj.insert("appendedTotal".into(), json!(0));
                obj.insert("change".into(), json!("unchanged"));
            }
            return Json(value);
        }
        watch::take_snapshot(&session)
    };
    let meta = match watch::read_meta(&snapshot.source_path) {
        Ok(meta) => meta,
        Err(_) => {
            let sessions_guard = state.sessions.lock().unwrap();
            let current = sessions_guard
                .get(&file_id)
                .map(|current| Arc::ptr_eq(current, &session_arc))
                .unwrap_or(false);
            if !current {
                return Json(json!({"error": "File not open"}));
            }
            let session = session_arc.lock().unwrap();
            let snapshot_still_matches = session.instance_id == snapshot.instance_id
                && session.generation == snapshot.generation
                && session.last_size == snapshot.last_size
                && session.last_mtime_ns == snapshot.last_mtime_ns;
            if !snapshot_still_matches {
                return Json(watch::status_json(&file_id, &session, "ready"));
            }
            let status = watch::status_json(&file_id, &session, "unavailable");
            drop(session);
            state.emit("fileWatchUpdated", vec![status.clone()]);
            drop(sessions_guard);
            return Json(status);
        }
    };
    if meta.size == snapshot.last_size && meta.mtime_ns == snapshot.last_mtime_ns {
        let session = session_arc.lock().unwrap();
        let label = if session.compressed { "unavailable" } else { "ready" };
        return Json(watch::status_json(&file_id, &session, label));
    }

    let new_generation = state.generation.fetch_add(1, Ordering::SeqCst) + 1;
    let (watch_job_seq, cancel) = {
        let mut session = session_arc.lock().unwrap();
        if session.instance_id != snapshot.instance_id || session.generation != snapshot.generation
        {
            return Json(watch::status_json(&file_id, &session, "ready"));
        }
        session.watch_job_seq += 1;
        let job_seq = session.watch_job_seq;
        let token = CancelToken::new();
        if let Some(previous) = session.watch_cancel.replace(token.clone()) {
            previous.cancel();
        }
        (job_seq, token)
    };
    let snapshot_for_job = snapshot.clone();
    let cancel_for_job = cancel.clone();
    let computed = tokio::task::spawn_blocking(move || {
        watch::compute_refresh(&snapshot_for_job, meta, new_generation, &cancel_for_job)
    })
    .await;
    let refresh = match computed {
        Ok(Ok(refresh)) => refresh,
        Ok(Err(CoreError::Cancelled)) => {
            return match state.get_session(&file_id) {
                Some(arc) => {
                    let session = arc.lock().unwrap();
                    let label = if session.compressed { "unavailable" } else { "ready" };
                    Json(watch::status_json(&file_id, &session, label))
                }
                None => Json(json!({"error": "File not open"})),
            };
        }
        Ok(Err(error)) => {
            eprintln!("[Watch] refresh failed for {file_id}: {error}");
            let sessions_guard = state.sessions.lock().unwrap();
            let current = sessions_guard
                .get(&file_id)
                .map(|current| Arc::ptr_eq(current, &session_arc))
                .unwrap_or(false);
            if !current {
                return Json(json!({"error": "File not open"}));
            }
            let mut session = session_arc.lock().unwrap();
            if session.watch_job_seq != watch_job_seq
                || session.generation != snapshot.generation
                || session.last_size != snapshot.last_size
                || session.last_mtime_ns != snapshot.last_mtime_ns
            {
                return Json(watch::status_json(&file_id, &session, "ready"));
            }
            session.watch_cancel = None;
            let status = watch::status_json(&file_id, &session, "unavailable");
            drop(session);
            state.emit("fileWatchUpdated", vec![status.clone()]);
            drop(sessions_guard);
            return Json(status);
        }
        Err(error) => {
            eprintln!("[Watch] job failed for {file_id}: {error}");
            return Json(json!({"error": "File not open"}));
        }
    };

    let sessions_guard = state.sessions.lock().unwrap();
    let current = sessions_guard
        .get(&file_id)
        .map(|current| Arc::ptr_eq(current, &session_arc))
        .unwrap_or(false);
    if !current {
        return Json(json!({"error": "File not open"}));
    }
    let mut session = session_arc.lock().unwrap();
    let committed = watch::try_commit_refresh(
        &mut session,
        &snapshot,
        refresh,
        meta,
        watch_job_seq,
    );
    if !committed {
        return Json(watch::status_json(&file_id, &session, "ready"));
    }
    let status = watch::status_json(&file_id, &session, "ready");
    drop(session);
    state.emit("fileWatchUpdated", vec![status.clone()]);
    drop(sessions_guard);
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

async fn export_logs(AxState(state): AxState<App>, Json(body): Json<Value>) -> Response {
    let file_id = body_str(&body, "file_id");
    let output_path = body_str(&body, "output_path");
    if let Some(response) = ensure_path_allowed(&state, output_path) {
        return response;
    }
    let format = body.get("format").and_then(Value::as_str).unwrap_or("txt").to_lowercase();
    let include_line_numbers = body_bool(&body, "include_line_numbers", true);
    let Some(session_arc) = state.get_session(file_id) else {
        return Json(json!({"success": false, "error": "File not found"})).into_response();
    };
    let session = session_arc.lock().unwrap();
    let (content, _, _) = render_export(&session, &format, include_line_numbers, usize::MAX);
    match fs::write(output_path, content) {
        Ok(_) => Json(json!({"success": true, "path": output_path})).into_response(),
        Err(error) => Json(json!({"success": false, "error": error.to_string()})).into_response(),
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

async fn search_workspace(
    AxState(state): AxState<App>,
    Json(body): Json<Value>,
) -> Response {
    let root = body_str(&body, "root").to_string();
    if let Some(response) = ensure_path_allowed(&state, &root) {
        return response;
    }
    let query = body_str(&body, "query").to_string();
    let regex = body_bool(&body, "regex", false);
    let case_sensitive = body_bool(&body, "case_sensitive", false);
    let whole_word = body_bool(&body, "whole_word", false);
    let max_results = body_i64(&body, "max_results", 1000).clamp(1, 5000) as usize;
    let started = Instant::now();
    if root.is_empty() || !Path::new(&root).is_dir() {
        return Json(json!({"error": "工作区目录不存在"})).into_response();
    }
    if query.is_empty() {
        return Json(json!({"root": root, "query": query, "files": [], "total": 0, "truncated": false})).into_response();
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
            })).into_response();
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
    })).into_response()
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
                "matches": session.match_len(),
                "visible": if session.result.visible.is_some() { json!(session.visible_len()) } else { Value::Null },
            }),
        );
    }
    let cache_stats = state.plan_cache.lock().unwrap().stats();
    Json(json!({
        "cache_stats": {
            "pipeline": {"memory_hit": cache_stats.hits, "sqlite_hit": 0, "computed": computed},
            "search": {"memory_hit": cache_stats.hits, "sqlite_hit": 0, "computed": computed},
        },
        "stats_cache": {
            "entries": cache_stats.entries,
            "used_bytes": cache_stats.used_bytes,
            "capacity_bytes": cache_stats.capacity_bytes,
            "evictions": cache_stats.evictions,
        },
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

#[cfg(feature = "embed-frontend")]
async fn serve_embedded(uri: axum::http::Uri) -> Response {
    use axum::http::header;
    let path = uri.path();
    if path == "/ws" || path == "/api" || path.starts_with("/api/") {
        return serve_fallback().await;
    }
    let found = embedded::lookup(path).or_else(|| {
        if !path.rsplit('/').next().unwrap_or("").contains('.') {
            embedded::lookup("index.html")
        } else {
            None
        }
    });
    match found {
        Some((bytes, mime)) => ([(header::CONTENT_TYPE, mime)], bytes).into_response(),
        None => serve_fallback().await,
    }
}

#[tokio::main]
async fn main() {
    let mut port: u16 = 12345;
    let mut host = String::from("127.0.0.1");
    let mut no_browser = false;
    let mut token: Option<String> = None;
    let mut read_only = false;
    let mut allowed_roots: Vec<String> = Vec::new();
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
            "--token" => {
                if let Some(value) = args.next() {
                    token = Some(value);
                }
            }
            "--read-only" => read_only = true,
            "--allowed-root" => {
                if let Some(value) = args.next() {
                    allowed_roots.push(value);
                }
            }
            "--version" => {
                println!("{}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "--help" | "-h" => {
                println!(
                    "Usage: loglayer [--port PORT] [--host HOST] [--no-browser] [--token TOKEN] [--read-only] [--allowed-root DIR]... [paths...]"
                );
                return;
            }
            _ if arg.starts_with("--") => {}
            _ => paths.push(arg),
        }
    }
    let state = Arc::new(AppState::new());
    let policy = AccessPolicy::resolve(&host, token, read_only, allowed_roots);
    state.set_access_policy(policy.clone());
    if !paths.is_empty() {
        *state.pending_cli_paths.lock().unwrap() = paths.clone();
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
        .layer(middleware::from_fn_with_state(
            state.clone(),
            access_middleware,
        ))
        .layer(tower_http::cors::CorsLayer::permissive());
    #[cfg(feature = "embed-frontend")]
    let app = api.fallback(serve_embedded);

    #[cfg(not(feature = "embed-frontend"))]
    let app = {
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
        if web_dir.exists() {
            let index = web_dir.join("index.html");
            let serve_dir = tower_http::services::ServeDir::new(&web_dir)
                .not_found_service(tower_http::services::ServeFile::new(&index));
            api.fallback_service(serve_dir)
        } else {
            api.fallback(serve_fallback)
        }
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
    let base_url = format!("http://{url_host}:{port}");
    let access_url = url_with_token(&base_url, policy.token.as_deref());
    eprintln!("[LogLayer] native host listening on {base_url}");
    if policy.generated_token {
        eprintln!(
            "[Access] Non-loopback host without --token; generated access token is embedded in the URL."
        );
    }
    if policy.token.is_some() {
        eprintln!("[Access] Token required; open {access_url}");
    }
    if !no_browser {
        #[cfg(target_os = "windows")]
        let _ = std::process::Command::new("cmd").args(["/C", "start", "", &access_url]).spawn();
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("open").arg(&access_url).spawn();
        #[cfg(all(unix, not(target_os = "macos")))]
        let _ = std::process::Command::new("xdg-open").arg(&access_url).spawn();
    }
    axum::serve(listener, app).await.expect("server");
}
