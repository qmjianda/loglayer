//! 类型化 RPC WebSocket 服务（仅本地回环场景）：单连接串行写回、事件序号、
//! 重连快照与订阅过滤。命令经 `WorkspaceHost` 单写者执行。

use crate::host::{command_blocked_in_read_only, WorkspaceHost};
use crate::state::AppState;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State as AxState};
use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use futures_util::{SinkExt, StreamExt};
use loglayer_core::cancel::CancelToken;
use loglayer_protocol::{
    ClientMessage, RpcCancel, RpcError, RpcEvent, RpcEventKind, RpcRequest, RpcResponse,
    RpcResult, RpcSubscribe, ServerMessage,
};
use serde_json::json;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

#[derive(Clone)]
pub struct RpcServerState {
    pub host: Arc<WorkspaceHost>,
}

pub fn rpc_router(host: Arc<WorkspaceHost>) -> Router {
    Router::new()
        .route("/rpc", get(rpc_ws_handler))
        .with_state(RpcServerState { host })
}

async fn rpc_ws_handler(
    ws: WebSocketUpgrade,
    AxState(server): AxState<RpcServerState>,
    Query(params): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    let state = server.host.state();
    let policy = state.access_policy();
    let origin = headers
        .get(axum::http::header::ORIGIN)
        .map(|value| value.to_str().unwrap_or(""));
    let host = headers
        .get(axum::http::header::HOST)
        .map(|value| value.to_str().unwrap_or(""));
    if !crate::access::origin_allowed(origin, host) {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({"detail": "Forbidden origin"})),
        )
            .into_response();
    }
    if policy.token.is_some() && !policy.token_matches(params.get("token").map(String::as_str)) {
        return (StatusCode::UNAUTHORIZED, Json(json!({"detail": "Unauthorized"})))
            .into_response();
    }
    ws.on_upgrade(move |socket| handle_rpc_socket(socket, server.host))
}

#[derive(Clone)]
struct SubscriptionState {
    last_sequence: u64,
    file_ids: Option<Vec<String>>,
}

fn event_file_id(event: &RpcEventKind) -> Option<&str> {
    match event {
        RpcEventKind::FileLoaded { file, .. } => Some(&file.file_id),
        RpcEventKind::FileClosed { file_id }
        | RpcEventKind::PipelineFinished { file_id, .. }
        | RpcEventKind::StatsFinished { file_id, .. }
        | RpcEventKind::OperationStarted { file_id, .. }
        | RpcEventKind::OperationProgress { file_id, .. }
        | RpcEventKind::OperationError { file_id, .. }
        | RpcEventKind::OperationStatusChanged { file_id, .. }
        | RpcEventKind::BookmarksChanged { file_id, .. } => Some(file_id),
        RpcEventKind::FileWatchUpdated { status } => Some(&status.file_id),
        RpcEventKind::WorkspaceOpened { .. }
        | RpcEventKind::PendingFilesCount { .. }
        | RpcEventKind::WorkspaceChanged { .. } => None,
    }
}

fn event_matches_filter(event: &RpcEventKind, filter: &Option<Vec<String>>) -> bool {
    let Some(file_ids) = filter else {
        return true;
    };
    match event_file_id(event) {
        Some(file_id) => file_ids.iter().any(|id| id == file_id),
        None => true,
    }
}

/// 处理单条连接：读循环 + 事件循环 + 单写回任务。
pub(crate) async fn handle_rpc_socket(socket: WebSocket, host: Arc<WorkspaceHost>) {
    let (mut sender, mut receiver) = socket.split();
    let (out_tx, mut out_rx) = mpsc::channel::<ServerMessage>(256);
    let writer = tokio::spawn(async move {
        while let Some(message) = out_rx.recv().await {
            let text = match serde_json::to_string(&message) {
                Ok(text) => text,
                Err(_) => continue,
            };
            if sender.send(Message::Text(text.into())).await.is_err() {
                break;
            }
        }
    });

    let state = host.state().clone();
    let mut event_rx = state.rpc_events.subscribe();
    let pending: Arc<Mutex<HashMap<String, CancelToken>>> = Arc::new(Mutex::new(HashMap::new()));
    let mut subscription: Option<SubscriptionState> = None;

    loop {
        tokio::select! {
            biased;
            incoming = receiver.next() => {
                let Some(message) = incoming else { break; };
                let message = match message {
                    Ok(message) => message,
                    Err(_) => break,
                };
                match message {
                    Message::Text(text) => {
                        handle_client_text(
                            &text,
                            &host,
                            &state,
                            &pending,
                            &out_tx,
                            &mut subscription,
                        )
                        .await;
                    }
                    Message::Close(_) => break,
                    Message::Ping(payload) => {
                        // axum 自动回复 Pong，无需额外处理。
                        let _ = payload;
                    }
                    _ => {}
                }
            }
            event = event_rx.recv() => {
                match event {
                    Ok(event) => {
                        let Some(sub) = subscription.as_ref() else { continue; };
                        if event.sequence <= sub.last_sequence {
                            continue;
                        }
                        if !event_matches_filter(&event.event, &sub.file_ids) {
                            if let Some(sub) = subscription.as_mut() {
                                sub.last_sequence = event.sequence;
                            }
                            continue;
                        }
                        let sequence = event.sequence;
                        if out_tx.send(ServerMessage::Event(event)).await.is_err() {
                            break;
                        }
                        if let Some(sub) = subscription.as_mut() {
                            sub.last_sequence = sequence;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                        // 事件积压丢失：推送一份新的权威快照供客户端重新投影。
                        let snapshot = match host.snapshot().await {
                            Ok(snapshot) => snapshot,
                            Err(_) => continue,
                        };
                        let last_sequence = snapshot.event_sequence;
                        let workspace_revision = snapshot.workspace_revision;
                        if let Some(sub) = subscription.as_mut() {
                            sub.last_sequence = last_sequence;
                            let message = ServerMessage::Event(RpcEvent {
                                sequence: last_sequence,
                                workspace_revision,
                                event: RpcEventKind::WorkspaceChanged { snapshot },
                            });
                            if out_tx.send(message).await.is_err() {
                                break;
                            }
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        }
    }
    for (_, token) in pending.lock().unwrap().drain() {
        token.cancel();
    }
    drop(out_tx);
    let _ = writer.await;
}

async fn handle_client_text(
    text: &str,
    host: &Arc<WorkspaceHost>,
    state: &Arc<AppState>,
    pending: &Arc<Mutex<HashMap<String, CancelToken>>>,
    out_tx: &mpsc::Sender<ServerMessage>,
    subscription: &mut Option<SubscriptionState>,
) {
    let message: ClientMessage = match serde_json::from_str(text) {
        Ok(message) => message,
        Err(error) => {
            let response = RpcResponse::err(
                "",
                RpcError::invalid_input(format!("invalid client frame: {error}")),
            );
            let _ = out_tx.send(ServerMessage::Response(response)).await;
            return;
        }
    };
    match message {
        ClientMessage::Request(request) => {
            handle_request(host, state, pending, out_tx, request);
        }
        ClientMessage::Cancel(cancel) => {
            cancel_request(pending, cancel);
        }
        ClientMessage::Subscribe(subscribe) => {
            handle_subscribe(host, out_tx, subscription, subscribe).await;
        }
    }
}

fn cancel_request(pending: &Arc<Mutex<HashMap<String, CancelToken>>>, cancel: RpcCancel) {
    if let Some(token) = pending.lock().unwrap().remove(&cancel.request_id) {
        token.cancel();
    }
}

fn handle_request(
    host: &Arc<WorkspaceHost>,
    state: &Arc<AppState>,
    pending: &Arc<Mutex<HashMap<String, CancelToken>>>,
    out_tx: &mpsc::Sender<ServerMessage>,
    request: RpcRequest,
) {
    let request_id = request.request_id.clone();
    if request_id.is_empty() {
        let response = RpcResponse::err("", RpcError::invalid_input("requestId is required"));
        let out_tx = out_tx.clone();
        tokio::spawn(async move {
            let _ = out_tx.send(ServerMessage::Response(response)).await;
        });
        return;
    }
    if pending.lock().unwrap().contains_key(&request_id) {
        let response = RpcResponse::err(
            request_id.clone(),
            RpcError::conflict("duplicate in-flight requestId").with_request_id(&request_id),
        );
        let out_tx = out_tx.clone();
        tokio::spawn(async move {
            let _ = out_tx.send(ServerMessage::Response(response)).await;
        });
        return;
    }
    let policy = state.access_policy();
    if policy.read_only && command_blocked_in_read_only(&request.command) {
        let response = RpcResponse::err(
            request_id.clone(),
            RpcError::unauthorized("read-only mode").with_request_id(&request_id),
        );
        let out_tx = out_tx.clone();
        tokio::spawn(async move {
            let _ = out_tx.send(ServerMessage::Response(response)).await;
        });
        return;
    }
    let token = CancelToken::new();
    pending
        .lock()
        .unwrap()
        .insert(request_id.clone(), token.clone());
    let host = host.clone();
    let pending = pending.clone();
    let out_tx = out_tx.clone();
    let expected_revision = request.expected_revision;
    let command = request.command;
    tokio::spawn(async move {
        let result = host
            .execute(&request_id, expected_revision, command, Some(token.clone()))
            .await;
        pending.lock().unwrap().remove(&request_id);
        let response = if token.is_cancelled() {
            RpcResponse::err(
                request_id.clone(),
                RpcError::cancelled("cancelled").with_request_id(&request_id),
            )
        } else {
            match result {
                Ok((revision, result)) => {
                    RpcResponse::ok(request_id.clone(), revision, result)
                }
                Err(error) => RpcResponse::err(request_id.clone(), error.with_request_id(&request_id)),
            }
        };
        let _ = out_tx.send(ServerMessage::Response(response)).await;
    });
}

async fn handle_subscribe(
    host: &Arc<WorkspaceHost>,
    out_tx: &mpsc::Sender<ServerMessage>,
    subscription: &mut Option<SubscriptionState>,
    subscribe: RpcSubscribe,
) {
    match host.snapshot().await {
        Ok(snapshot) => {
            let sequence = snapshot.event_sequence;
            let revision = snapshot.workspace_revision;
            let response = RpcResponse::ok(
                subscribe.request_id,
                revision,
                RpcResult::Snapshot { snapshot },
            );
            if out_tx.send(ServerMessage::Response(response)).await.is_err() {
                return;
            }
            let file_ids = subscribe.file_ids.filter(|ids| !ids.is_empty());
            let _ = subscribe.since_sequence;
            *subscription = Some(SubscriptionState {
                last_sequence: sequence,
                file_ids,
            });
        }
        Err(error) => {
            let _ = out_tx
                .send(ServerMessage::Response(RpcResponse::err(
                    subscribe.request_id,
                    error,
                )))
                .await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::AccessPolicy;
    use futures_util::{SinkExt, StreamExt};
    use loglayer_protocol::{
        ClientMessage, ExportFormat, LayerDto, RpcCancel, RpcCommand, RpcErrorCode, RpcEventKind,
        RpcRequest, RpcResult, RpcSubscribe, ServerMessage, WorkspaceSnapshot,
    };
    use std::collections::BTreeMap;
    use std::io::Write;
    use tokio_tungstenite::tungstenite::Message as TMessage;
    use tokio_tungstenite::{connect_async, MaybeTlsStream, WebSocketStream};

    type Ws = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

    struct Conn {
        ws: Ws,
        events: Vec<RpcEvent>,
    }

    impl Conn {
        async fn connect(url: &str) -> Self {
            let (ws, _) = connect_async(url).await.expect("ws connect");
            Self {
                ws,
                events: Vec::new(),
            }
        }

        async fn send(&mut self, message: &ClientMessage) {
            self.ws
                .send(TMessage::Text(
                    serde_json::to_string(message).unwrap().into(),
                ))
                .await
                .unwrap();
        }

        async fn send_raw(&mut self, text: &str) {
            self.ws
                .send(TMessage::Text(text.into()))
                .await
                .unwrap();
        }

        async fn request(
            &mut self,
            request_id: &str,
            command: RpcCommand,
            expected_revision: Option<u64>,
        ) {
            self.send(&ClientMessage::Request(RpcRequest {
                request_id: request_id.to_string(),
                expected_revision,
                command,
            }))
            .await;
        }

        async fn next_message(&mut self) -> ServerMessage {
            loop {
                match self.ws.next().await.expect("ws closed").expect("ws error") {
                    TMessage::Text(text) => {
                        return serde_json::from_str::<ServerMessage>(text.as_ref()).unwrap()
                    }
                    TMessage::Ping(_) | TMessage::Pong(_) | TMessage::Binary(_) => continue,
                    other => panic!("unexpected ws frame: {other:?}"),
                }
            }
        }

        async fn response(&mut self, request_id: &str) -> RpcResponse {
            loop {
                match self.next_message().await {
                    ServerMessage::Response(response)
                        if response.request_id() == request_id =>
                    {
                        return response;
                    }
                    ServerMessage::Response(_) => {}
                    ServerMessage::Event(event) => self.events.push(event),
                }
            }
        }

        async fn expect_ok(&mut self, request_id: &str) -> (u64, RpcResult) {
            match self.response(request_id).await {
                RpcResponse::Ok {
                    workspace_revision,
                    result,
                    ..
                } => (workspace_revision, result),
                RpcResponse::Err { error, .. } => {
                    panic!("expected ok, got error: {error:?}")
                }
            }
        }

        async fn expect_err(&mut self, request_id: &str) -> RpcError {
            match self.response(request_id).await {
                RpcResponse::Err { error, .. } => error,
                RpcResponse::Ok { result, .. } => panic!("expected error, got ok: {result:?}"),
            }
        }

        async fn subscribe(&mut self, request_id: &str) -> WorkspaceSnapshot {
            self.send(&ClientMessage::Subscribe(RpcSubscribe {
                request_id: request_id.to_string(),
                since_sequence: None,
                file_ids: None,
            }))
            .await;
            let (_, result) = self.expect_ok(request_id).await;
            match result {
                RpcResult::Snapshot { snapshot } => snapshot,
                other => panic!("expected snapshot, got {other:?}"),
            }
        }

        async fn wait_event<F: Fn(&RpcEventKind) -> bool>(&mut self, predicate: F) -> RpcEvent {
            if let Some(index) = self
                .events
                .iter()
                .position(|event| predicate(&event.event))
            {
                return self.events.remove(index);
            }
            loop {
                match self.next_message().await {
                    ServerMessage::Event(event) => {
                        if predicate(&event.event) {
                            return event;
                        }
                        self.events.push(event);
                    }
                    ServerMessage::Response(_) => {}
                }
            }
        }
    }

    async fn start_server() -> (
        String,
        Arc<WorkspaceHost>,
        Arc<AppState>,
        tokio::task::JoinHandle<()>,
    ) {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        assert!(addr.ip().is_loopback());
        let app = rpc_router(host.clone());
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        (format!("ws://{addr}/rpc"), host, state, server)
    }

    fn temp_log(content: &str) -> tempfile::NamedTempFile {
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all(content.as_bytes()).unwrap();
        f.flush().unwrap();
        f
    }

    fn filter_layer(id: &str, query: &str) -> LayerDto {
        LayerDto {
            id: id.to_string(),
            kind: "FILTER".to_string(),
            name: "filter".to_string(),
            enabled: true,
            is_locked: None,
            is_collapsed: None,
            is_system_managed: None,
            group_id: None,
            config: BTreeMap::from([("query".to_string(), json!(query))]),
        }
    }

    async fn open_file(conn: &mut Conn, id: &str, file_id: &str, path: &str) {
        conn.request(
            id,
            RpcCommand::OpenFile {
                file_id: file_id.to_string(),
                path: path.to_string(),
                encoding: None,
            },
            None,
        )
        .await;
        let (_, result) = conn.expect_ok(id).await;
        assert!(matches!(result, RpcResult::FileInfo { .. }));
    }

    #[tokio::test]
    async fn ws_snapshot_open_read_bookmark_close_flow() {
        let (url, _host, _state, server) = start_server().await;
        let mut conn = Conn::connect(&url).await;
        let snapshot = conn.subscribe("sub-1").await;
        assert_eq!(snapshot.workspace_revision, 0);
        assert_eq!(snapshot.event_sequence, 0);
        assert!(snapshot.open_files.is_empty());

        let file = temp_log("alpha line\nbeta line\ngamma line\n");
        let path = file.path().to_string_lossy().to_string();
        open_file(&mut conn, "open-1", "f1", &path).await;
        let event = conn
            .wait_event(|e| matches!(e, RpcEventKind::FileLoaded { file, .. } if file.file_id == "f1"))
            .await;
        assert!(event.sequence >= 1);

        conn.request("snap-1", RpcCommand::GetSnapshot, None).await;
        let (revision, snapshot_result) = conn.expect_ok("snap-1").await;
        let snapshot = match snapshot_result {
            RpcResult::Snapshot { snapshot } => snapshot,
            other => panic!("unexpected {other:?}"),
        };
        assert_eq!(snapshot.workspace_revision, revision);
        assert_eq!(snapshot.open_files.len(), 1);
        assert_eq!(snapshot.open_files[0].visible_len, 3);
        assert!(snapshot.open_files[0].source_id.0.starts_with("src-"));
        let serialized = serde_json::to_string(&snapshot).unwrap();
        assert!(!serialized.contains(&path), "snapshot leaked absolute path");

        conn.request(
            "lines-1",
            RpcCommand::ReadVisibleLines {
                file_id: "f1".into(),
                start_line: 0,
                count: 10,
                session_id: None,
                revision: None,
            },
            None,
        )
        .await;
        let (_, lines_result) = conn.expect_ok("lines-1").await;
        let lines = match lines_result {
            RpcResult::VisibleLines { lines } => lines,
            other => panic!("unexpected {other:?}"),
        };
        assert_eq!(lines.rows.len(), 3);
        assert_eq!(
            lines.rows[0].as_ref().map(|row| row.content.as_str()),
            Some("alpha line")
        );

        conn.request(
            "bookmark-1",
            RpcCommand::ToggleBookmark {
                file_id: "f1".into(),
                line_index: 1,
            },
            None,
        )
        .await;
        let (_, bookmark_result) = conn.expect_ok("bookmark-1").await;
        match bookmark_result {
            RpcResult::Bookmarks { bookmarks } => {
                assert_eq!(bookmarks.len(), 1);
                assert_eq!(bookmarks[0].line_index, 1);
            }
            other => panic!("unexpected {other:?}"),
        }

        conn.request(
            "close-1",
            RpcCommand::CloseFile {
                file_id: "f1".into(),
            },
            None,
        )
        .await;
        let (_, closed) = conn.expect_ok("close-1").await;
        assert!(matches!(closed, RpcResult::Ack { ok: true }));
        conn.request("snap-2", RpcCommand::GetSnapshot, None).await;
        let (_, snapshot_result) = conn.expect_ok("snap-2").await;
        let snapshot = match snapshot_result {
            RpcResult::Snapshot { snapshot } => snapshot,
            other => panic!("unexpected {other:?}"),
        };
        assert!(snapshot.open_files.is_empty());
        server.abort();
    }

    #[tokio::test]
    async fn ws_reconnect_snapshot_and_monotonic_sequence() {
        let (url, _host, _state, server) = start_server().await;
        let file_a = temp_log("a1\na2\n");
        let file_b = temp_log("b1\nb2\n");
        let mut ws1 = Conn::connect(&url).await;
        let _ = ws1.subscribe("sub-1").await;
        open_file(
            &mut ws1,
            "open-a",
            "a",
            &file_a.path().to_string_lossy(),
        )
        .await;
        let first_event = ws1
            .wait_event(|e| matches!(e, RpcEventKind::FileLoaded { .. }))
            .await;
        assert!(first_event.sequence >= 1);
        drop(ws1);

        // 断线期间另一连接改变状态（打开第二个文件 + 书签）
        let mut ws2 = Conn::connect(&url).await;
        let snapshot2 = ws2.subscribe("sub-2").await;
        assert_eq!(snapshot2.open_files.len(), 1);
        open_file(
            &mut ws2,
            "open-b",
            "b",
            &file_b.path().to_string_lossy(),
        )
        .await;
        ws2.request(
            "bookmark-b",
            RpcCommand::ToggleBookmark {
                file_id: "b".into(),
                line_index: 0,
            },
            None,
        )
        .await;
        let _ = ws2.expect_ok("bookmark-b").await;
        let event1 = ws2
            .wait_event(|e| matches!(e, RpcEventKind::BookmarksChanged { .. }))
            .await;
        assert!(event1.sequence > snapshot2.event_sequence);
        drop(ws2);

        // 重连：只以新快照恢复当前完整状态
        let mut ws3 = Conn::connect(&url).await;
        let snapshot3 = ws3.subscribe("sub-3").await;
        assert_eq!(snapshot3.open_files.len(), 2);
        assert!(snapshot3.event_sequence >= event1.sequence);
        assert!(snapshot3.workspace_revision > snapshot2.workspace_revision);

        // 后续事件序号严格大于快照序号且单调递增
        ws3.request(
            "toggle-a",
            RpcCommand::ToggleBookmark {
                file_id: "a".into(),
                line_index: 1,
            },
            None,
        )
        .await;
        let _ = ws3.expect_ok("toggle-a").await;
        let event2 = ws3
            .wait_event(|e| matches!(e, RpcEventKind::BookmarksChanged { file_id, .. } if file_id == "a"))
            .await;
        assert!(event2.sequence > snapshot3.event_sequence);
        ws3.request(
            "toggle-a2",
            RpcCommand::ToggleBookmark {
                file_id: "a".into(),
                line_index: 0,
            },
            None,
        )
        .await;
        let _ = ws3.expect_ok("toggle-a2").await;
        let event3 = ws3
            .wait_event(|e| matches!(e, RpcEventKind::BookmarksChanged { file_id, .. } if file_id == "a"))
            .await;
        assert!(event3.sequence > event2.sequence);
        server.abort();
    }

    #[tokio::test]
    async fn ws_revision_conflict_and_stale_view_rejected() {
        let (url, _host, _state, server) = start_server().await;
        let mut conn = Conn::connect(&url).await;
        let _ = conn.subscribe("sub").await;
        let file = temp_log("one\ntwo\nthree\n");
        open_file(
            &mut conn,
            "open",
            "f",
            &file.path().to_string_lossy(),
        )
        .await;
        conn.request("snap-open", RpcCommand::GetSnapshot, None).await;
        let (revision_after_open, _) = conn.expect_ok("snap-open").await;
        assert!(revision_after_open >= 1);

        // 过期 expectedRevision 的修改被拒绝
        conn.request(
            "stale-apply",
            RpcCommand::ApplyView {
                file_id: "f".into(),
                layers: vec![filter_layer("l1", "one")],
                search: None,
            },
            Some(revision_after_open - 1),
        )
        .await;
        let error = conn.expect_err("stale-apply").await;
        assert_eq!(error.code, RpcErrorCode::Conflict);
        assert_eq!(
            error.context.get("currentRevision").map(String::as_str),
            Some(revision_after_open.to_string().as_str())
        );

        // 过期视图 revision 的读取返回 stale（不返回伪空数据）
        conn.request(
            "stale-lines",
            RpcCommand::ReadVisibleLines {
                file_id: "f".into(),
                start_line: 0,
                count: 10,
                session_id: Some("wrong-session".into()),
                revision: Some(999),
            },
            None,
        )
        .await;
        let error = conn.expect_err("stale-lines").await;
        assert_eq!(error.code, RpcErrorCode::Stale);

        conn.request("snap", RpcCommand::GetSnapshot, None).await;
        let (_, snapshot_result) = conn.expect_ok("snap").await;
        let snapshot = match snapshot_result {
            RpcResult::Snapshot { snapshot } => snapshot,
            other => panic!("unexpected {other:?}"),
        };
        assert_eq!(snapshot.workspace_revision, revision_after_open);
        assert!(snapshot.open_files[0].layers.is_empty());
        server.abort();
    }

    #[tokio::test]
    async fn ws_cancel_long_request_and_invalid_frame_errors() {
        let (url, _host, _state, server) = start_server().await;
        let mut conn = Conn::connect(&url).await;
        let _ = conn.subscribe("sub").await;
        let mut content = String::new();
        for i in 0..150_000 {
            content.push_str(&format!("2024-01-15 10:00:00 INFO payload line {i}\n"));
        }
        let file = temp_log(&content);
        open_file(
            &mut conn,
            "open",
            "f",
            &file.path().to_string_lossy(),
        )
        .await;

        conn.request(
            "slow-search",
            RpcCommand::ApplyView {
                file_id: "f".into(),
                layers: vec![filter_layer("l1", "NOT-PRESENT-LONG-SCAN")],
                search: None,
            },
            None,
        )
        .await;
        let _ = conn
            .wait_event(|e| {
                matches!(e, RpcEventKind::OperationStarted { file_id, .. } if file_id == "f")
            })
            .await;
        conn.send(&ClientMessage::Cancel(RpcCancel {
            request_id: "slow-search".into(),
        }))
        .await;
        let error = conn.expect_err("slow-search").await;
        assert_eq!(error.code, RpcErrorCode::Cancelled);
        let snapshot = conn.subscribe("sub-after-cancel").await;
        let file_snapshot = &snapshot.open_files[0];
        assert_eq!(file_snapshot.layers.len(), 0, "cancelled result must not commit");
        assert_eq!(file_snapshot.visible_len, 150_000);

        // 非法帧 / 非法形状返回结构化错误
        conn.send_raw("not-json").await;
        match conn.next_message().await {
            ServerMessage::Response(RpcResponse::Err { request_id, error }) => {
                assert_eq!(request_id, "");
                assert_eq!(error.code, RpcErrorCode::InvalidInput);
            }
            other => panic!("unexpected {other:?}"),
        }
        conn.send_raw(r#"{"type":"request","requestId":"bad"}"#).await;
        match conn.next_message().await {
            ServerMessage::Response(RpcResponse::Err { error, .. }) => {
                assert_eq!(error.code, RpcErrorCode::InvalidInput);
            }
            other => panic!("unexpected {other:?}"),
        }
        server.abort();
    }

    #[tokio::test]
    async fn ws_read_only_allows_read_compute_and_blocks_file_export() {
        let (url, _host, state, server) = start_server().await;
        let log_file = temp_log("read only alpha\nread only beta\n");
        let export_path = std::env::temp_dir().join(format!(
            "loglayer-read-only-export-{}.txt",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&export_path);
        let mut policy = AccessPolicy::default();
        policy.read_only = true;
        state.set_access_policy(policy);
        let mut conn = Conn::connect(&url).await;
        let _ = conn.subscribe("sub-ro").await;

        conn.request("ro-snap", RpcCommand::GetSnapshot, None).await;
        let (_, result) = conn.expect_ok("ro-snap").await;
        assert!(matches!(result, RpcResult::Snapshot { .. }));

        open_file(&mut conn, "ro-open", "f", &log_file.path().to_string_lossy()).await;

        conn.request(
            "ro-search",
            RpcCommand::Search {
                file_id: "f".into(),
                query: "read".into(),
                regex: false,
                case_sensitive: false,
                whole_word: false,
                mode: loglayer_protocol::SearchMode::Highlight,
            },
            None,
        )
        .await;
        let _ = conn.expect_ok("ro-search").await;

        conn.request(
            "ro-export",
            RpcCommand::ExportLogs {
                file_id: "f".into(),
                output_path: export_path.to_string_lossy().to_string(),
                format: ExportFormat::Txt,
                include_line_numbers: false,
            },
            None,
        )
        .await;
        let error = conn.expect_err("ro-export").await;
        assert_eq!(error.code, RpcErrorCode::Unauthorized);
        assert!(!export_path.exists(), "只读模式不得写出导出文件");

        conn.request(
            "ro-bookmark",
            RpcCommand::ToggleBookmark {
                file_id: "f".into(),
                line_index: 0,
            },
            None,
        )
        .await;
        let error = conn.expect_err("ro-bookmark").await;
        assert_eq!(error.code, RpcErrorCode::Unauthorized);

        server.abort();
    }

    #[tokio::test]
    async fn ws_token_and_read_only_access_control() {
        let (url, _host, state, server) = start_server().await;
        let mut policy = AccessPolicy::default();
        policy.read_only = true;
        state.set_access_policy(policy);
        let mut conn = Conn::connect(&url).await;
        let _ = conn.subscribe("sub").await;
        conn.request(
            "denied-export",
            RpcCommand::ExportLogs {
                file_id: "missing".into(),
                output_path: "/tmp/loglayer-read-only-denied.txt".into(),
                format: ExportFormat::Txt,
                include_line_numbers: false,
            },
            None,
        )
        .await;
        let error = conn.expect_err("denied-export").await;
        assert_eq!(error.code, RpcErrorCode::Unauthorized);
        // 只读模式保持读取命令可用
        conn.request("ping", RpcCommand::Ping, None).await;
        let _ = conn.expect_ok("ping").await;
        drop(conn);

        let mut policy = AccessPolicy::default();
        policy.token = Some("secret-token".into());
        state.set_access_policy(policy);
        assert!(connect_async(&url).await.is_err());
        let mut authed = Conn::connect(&format!("{url}?token=secret-token")).await;
        let _ = authed.subscribe("sub-auth").await;
        authed.request("ping-auth", RpcCommand::Ping, None).await;
        let _ = authed.expect_ok("ping-auth").await;
        // 只读命令可读取空快照 / 错误仍为结构化分类
        authed
            .request(
                "export-none",
                RpcCommand::ExportVisibleContent {
                    file_id: "missing".into(),
                    format: ExportFormat::Txt,
                    include_line_numbers: true,
                },
                None,
            )
            .await;
        let error = authed.expect_err("export-none").await;
        assert_eq!(error.code, RpcErrorCode::NotFound);
        server.abort();
    }
    #[tokio::test]
    async fn ws_rejects_cross_origin_browser_handshake() {
        use tokio_tungstenite::tungstenite::client::IntoClientRequest;
        use tokio_tungstenite::tungstenite::http::HeaderValue;

        let (url, _host, _state, server) = start_server().await;

        let mut evil = url.clone().into_client_request().unwrap();
        evil.headers_mut()
            .insert("Origin", HeaderValue::from_static("https://evil.example"));
        let err = connect_async(evil).await.unwrap_err();
        match err {
            tokio_tungstenite::tungstenite::Error::Http(response) => {
                assert_eq!(response.status().as_u16(), 403);
            }
            other => panic!("expected HTTP 403, got {other:?}"),
        }

        let mut same_origin = url.clone().into_client_request().unwrap();
        same_origin
            .headers_mut()
            .insert("Origin", HeaderValue::from_static("http://localhost:3000"));
        let _ = connect_async(same_origin)
            .await
            .expect("loopback origin allowed");

        server.abort();
    }
}