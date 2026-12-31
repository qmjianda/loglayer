//! 单写者 `WorkspaceHost`：RPC 命令循环、版本栅栏提交与结构化事件。
//!
//! - 变更命令经 mpsc 进入单一 actor 串行执行；重计算（打开/索引/过滤/搜索/编码）在线程池外完成，
//!   再以带 `(file instance, source generation, job_seq)` 的提交消息回到 actor，过期结果丢弃。
//! - 读路径（行窗口/检索/导出等）不经过 actor 队列，直接读取不可变源快照与已提交结果。
//! - 每次成功变更原子提交后递增 `workspace_revision`；事件带单调 `sequence` 与当前 revision。

use crate::cache::CacheStats;
use crate::conversion::{inspection_to_dto, snapshot_dto_to_core};
use crate::export_view::{ExportError, FILE_VIEW_UNAVAILABLE};
use crate::state::{
    ensure_source_baseline_for_read, layers_allow_cache,
    plan_cache_key, AppState, PendingOpen, Session, SourceBaselineState,
};
use crate::watch;
use loglayer_core::cancel::CancelToken;
use loglayer_core::compressed::{is_gzip_path, materialize_gzip};
use loglayer_core::export::{
    ExportFormat as CoreExportFormat, ExportOptions, MAX_EXPORT_LINES,
};
use loglayer_core::json_data::{detect_json_lines, JsonLinesInfo};
use loglayer_core::layers::{
    parse_layers, required_time_summary_formats, LayerSpec, SearchConfig,
};
use loglayer_core::plan::{compute_plan_with_summaries_and_progress, PlanResult};
use loglayer_core::search::LineMatcher;
use loglayer_core::source::{CoreError, ScanSource, SourceFile};
use loglayer_core::text_validation::{self, TextInspection, ValidationError};
use loglayer_core::time_index::{
    build_chunk_time_summaries_with_progress, empty_time_summary_cache, CachedTimeSummary,
    TimeSummaryMap,
};
use loglayer_protocol::{
    CacheConfigDto, DiagnosticsReport, DirectoryEntry, DisplayLayout, DisplayRows, EncodingOption,
    ExportContentDto, ExportFormat as ProtoExportFormat, FolderLogFile, LayerStatsDto, LineByIndex,
    LineRow, NavigationDirection, ReadyItem, RpcCommand, RpcError, RpcErrorCode, RpcResult,
    SearchConfigDto, SearchMode, SearchPageRow, SessionDiagnostic, VisibleLines, WatchState,
    WorkerConfigDto,
    WorkspaceConfigDto, WorkspaceSearchFile, WorkspaceSearchMatch, WorkspaceSearchResultDto,
    WorkspaceSnapshot, RPC_PROTOCOL_VERSION,
};
use serde_json::json;
use std::collections::{BTreeMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tokio::sync::{mpsc, oneshot};

type HostResult = Result<(u64, RpcResult), RpcError>;

/// 类型化 RPC 宿主入口：对外只暴露命令执行与快照读取，内部 actor 独占写权限。
pub struct WorkspaceHost {
    state: Arc<AppState>,
    tx: mpsc::Sender<HostMsg>,
}

enum HostMsg {
    Call {
        request_id: String,
        expected_revision: Option<u64>,
        command: RpcCommand,
        cancel: CancelToken,
        reply: oneshot::Sender<HostResult>,
    },
    Snapshot {
        reply: oneshot::Sender<Result<WorkspaceSnapshot, RpcError>>,
    },
    CommitOpen {
        workspace_epoch: u64,
        open_request_id: String,
        file_id: String,
        session: Session,
        duration_ms: u64,
        reply: oneshot::Sender<HostResult>,
    },
    CommitEncoding {
        file_id: String,
        session_arc: Arc<Mutex<Session>>,
        job_seq: u64,
        generation: u64,
        new_source: SourceFile,
        plan: PlanResult,
        json_info: JsonLinesInfo,
        new_generation: u64,
        cancel: CancelToken,
        reply: oneshot::Sender<HostResult>,
    },
    CommitPlan {
        file_id: String,
        session_arc: Arc<Mutex<Session>>,
        job_seq: u64,
        generation: u64,
        layers: Vec<LayerSpec>,
        layers_json: String,
        search: Option<SearchConfig>,
        plan: Arc<PlanResult>,
        cache_key: Option<String>,
        computed_here: bool,
        duration_ms: u64,
        cancel: CancelToken,
        reply: oneshot::Sender<HostResult>,
    },
    CommitWatch {
        file_id: String,
        session_arc: Arc<Mutex<Session>>,
        snapshot: watch::WatchSnapshot,
        refresh: watch::WatchRefresh,
        meta: watch::WatchMeta,
        watch_job_seq: u64,
        reply: oneshot::Sender<HostResult>,
    },
}

struct ProgressEmitter {
    state: Arc<AppState>,
    file_id: String,
    operation: &'static str,
    last_percent: AtomicU64,
}

impl ProgressEmitter {
    fn new(state: Arc<AppState>, file_id: String, operation: &'static str) -> Arc<Self> {
        let emitter = Arc::new(Self {
            state,
            file_id,
            operation,
            last_percent: AtomicU64::new(0),
        });
        emitter.emit_started();
        emitter
    }

    fn emit_started(&self) {
        self.state.emit_rpc_event(loglayer_protocol::RpcEventKind::OperationStarted {
            file_id: self.file_id.clone(),
            operation: self.operation.to_string(),
        });
    }

    fn emit_fraction(&self, fraction: f32) {
        let pct = (fraction.clamp(0.0, 1.0) * 100.0).round() as u64;
        self.emit_percent(pct);
    }

    fn emit_percent(&self, pct: u64) {
        let pct = pct.min(100);
        let previous = self.last_percent.load(Ordering::Relaxed);
        if pct <= previous || (pct < 100 && pct.saturating_sub(previous) < 5) {
            return;
        }
        if self
            .last_percent
            .compare_exchange(previous, pct, Ordering::SeqCst, Ordering::Relaxed)
            .is_ok()
        {
            self.state.emit_rpc_event(loglayer_protocol::RpcEventKind::OperationProgress {
                file_id: self.file_id.clone(),
                operation: self.operation.to_string(),
                percent: pct as u32,
            });
        }
    }
}

impl WorkspaceHost {
    pub fn spawn(state: Arc<AppState>) -> Arc<Self> {
        let (tx, rx) = mpsc::channel(128);
        let host = Arc::new(Self {
            state: state.clone(),
            tx: tx.clone(),
        });
        tokio::spawn(run_actor(state, rx, tx));
        host
    }

    pub fn state(&self) -> &Arc<AppState> {
        &self.state
    }

    /// 执行一条 RPC 命令；读命令直接走快路径，变更命令进入单写者 actor。
    pub async fn execute(
        &self,
        request_id: &str,
        expected_revision: Option<u64>,
        command: RpcCommand,
        cancel: Option<CancelToken>,
    ) -> Result<(u64, RpcResult), RpcError> {
        if let Some(expected) = expected_revision {
            let current = self.state.workspace_revision();
            if expected != current {
                return Err(
                    RpcError::conflict("workspace revision mismatch")
                        .with_request_id(request_id)
                        .with_context("expectedRevision", expected.to_string())
                        .with_context("currentRevision", current.to_string()),
                );
            }
        }
        if let Some(token) = cancel.as_ref() {
            if token.is_cancelled() {
                return Err(RpcError::cancelled("cancelled").with_request_id(request_id));
            }
        }
        if command_is_read_only(&command) {
            let result = execute_read(&self.state, command).await?;
            if let Some(token) = cancel.as_ref() {
                if token.is_cancelled() {
                    return Err(RpcError::cancelled("cancelled").with_request_id(request_id));
                }
            }
            let revision = self.state.workspace_revision();
            return Ok((revision, result));
        }
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(HostMsg::Call {
                request_id: request_id.to_string(),
                expected_revision,
                command,
                cancel: cancel.unwrap_or_default(),
                reply,
            })
            .await
            .map_err(|_| {
                RpcError::unavailable("workspace host stopped").with_request_id(request_id)
            })?;
        rx.await
            .map_err(|_| RpcError::unavailable("workspace host dropped reply").with_request_id(request_id))?
    }

    /// 订阅/重连时获取权威快照（经 actor 串行获取，与已提交状态一致）。
    pub async fn snapshot(&self) -> Result<loglayer_protocol::WorkspaceSnapshot, RpcError> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(HostMsg::Snapshot { reply })
            .await
            .map_err(|_| RpcError::unavailable("workspace host stopped"))?;
        rx.await
            .map_err(|_| RpcError::unavailable("workspace host dropped reply"))?
    }
}

/// 单次可见行读取上限，防止超大窗口请求造成无界分配/序列化。
const MAX_VISIBLE_LINE_WINDOW: usize = 2_000;
/// 单次搜索匹配范围请求上限。
const MAX_SEARCH_MATCHES_RANGE: usize = 10_000;

/// 执行路由分类：返回 true 的命令直接走无锁读路径，其余进入单写者 actor。
/// 注意：该分类包含若干“非写入但需串行化”的命令（如 `Ready`/`GetSnapshot`/`OpenFile`/`Search`），
/// 不可用于只读模式门禁；只读模式见 `command_blocked_in_read_only`。
pub(crate) fn command_is_read_only(command: &RpcCommand) -> bool {
    !matches!(
        command,
        RpcCommand::GetSnapshot
            | RpcCommand::Ready
            | RpcCommand::CliOpenPaths { .. }
            | RpcCommand::OpenWorkspace { .. }
            | RpcCommand::OpenFile { .. }
            | RpcCommand::CloseFile { .. }
            | RpcCommand::SetFileEncoding { .. }
            | RpcCommand::ApplyView { .. }
            | RpcCommand::SetDecorations { .. }
            | RpcCommand::Search { .. }
            | RpcCommand::SetHiddenRunExpanded { .. }
            | RpcCommand::CollapseAllHiddenRuns { .. }
            | RpcCommand::RevealPhysicalLine { .. }
            | RpcCommand::ToggleBookmark { .. }
            | RpcCommand::ClearBookmarks { .. }
            | RpcCommand::UpdateBookmarkComment { .. }
            | RpcCommand::CheckFileWatch { .. }
            | RpcCommand::PutWorkspaceState { .. }
            | RpcCommand::PutWorkspaceFiles { .. }
            | RpcCommand::RemoveWorkspaceFile { .. }
            | RpcCommand::SaveWorkspaceConfig { .. }
            | RpcCommand::SetCacheConfig { .. }
            | RpcCommand::ClearCache
            | RpcCommand::SetWorkerConfig { .. }
            | RpcCommand::ConvertInvalidLog { .. }
            | RpcCommand::CancelInvalidLogConversion { .. }
    )
}

/// 只读模式（`--read-only`）必须拒绝的显式写入类命令；读取/计算/会话内视图命令保持可用。
pub(crate) fn command_blocked_in_read_only(command: &RpcCommand) -> bool {
    matches!(
        command,
        RpcCommand::ExportLogs { .. }
            | RpcCommand::ConvertInvalidLog { .. }
            | RpcCommand::CancelInvalidLogConversion { .. }
            | RpcCommand::PutWorkspaceState { .. }
            | RpcCommand::PutWorkspaceFiles { .. }
            | RpcCommand::RemoveWorkspaceFile { .. }
            | RpcCommand::SaveWorkspaceConfig { .. }
            | RpcCommand::ToggleBookmark { .. }
            | RpcCommand::ClearBookmarks { .. }
            | RpcCommand::UpdateBookmarkComment { .. }
            | RpcCommand::SetCacheConfig { .. }
            | RpcCommand::ClearCache
            | RpcCommand::SetWorkerConfig { .. }
    )
}

fn invalid_log_rpc_error(inspection: &TextInspection, request_id: &str) -> RpcError {
    let (code, message, code_text) = match inspection.status.as_str() {
        "encoding_mismatch" => (
            RpcErrorCode::EncodingMismatch,
            "encoding mismatch",
            "encoding_mismatch",
        ),
        "binary" => (RpcErrorCode::BinaryFile, "binary file", "binary_file"),
        _ => (RpcErrorCode::InvalidTextFile, "invalid text file", "invalid_text_file"),
    };
    RpcError::new(code, message)
        .with_request_id(request_id)
        .with_context("code", code_text)
        .with_context("status", inspection.status.clone())
        .with_inspection(inspection_to_dto(inspection))
}

fn validation_error_to_core(error: ValidationError) -> CoreError {
    match error {
        ValidationError::Io(err) => CoreError::Io(err),
        ValidationError::Cancelled => CoreError::Cancelled,
        ValidationError::UnsupportedEncoding(message) => CoreError::InvalidEncoding(message),
    }
}

fn map_validation_error(error: ValidationError, request_id: &str) -> RpcError {
    map_core_error(validation_error_to_core(error), request_id)
}

fn map_core_error(error: CoreError, request_id: &str) -> RpcError {
    if let CoreError::InvalidLog(inspection) = &error {
        return invalid_log_rpc_error(inspection, request_id);
    }
    let (code, message) = match &error {
        CoreError::Cancelled => (RpcErrorCode::Cancelled, "cancelled".to_string()),
        CoreError::InvalidData(msg)
        | CoreError::InvalidPattern(msg)
        | CoreError::InvalidEncoding(msg)
        | CoreError::AppendConflict(msg) => (RpcErrorCode::InvalidInput, msg.clone()),
        CoreError::Io(err) => {
            let msg = err.to_string();
            let lower = msg.to_lowercase();
            if lower.contains("no such file") || lower.contains("not found") || lower.contains("os error 2")
            {
                (RpcErrorCode::NotFound, msg)
            } else if lower.contains("invalid gzip")
                || lower.contains("corrupt")
                || lower.contains("unexpected end")
            {
                (RpcErrorCode::InvalidInput, msg)
            } else {
                (RpcErrorCode::Internal, msg)
            }
        }
        CoreError::InvalidLog(_) => unreachable!(),
    };
    RpcError::new(code, message).with_request_id(request_id)
}

fn parse_workspace_config(text: &str) -> Option<WorkspaceConfigDto> {
    if text.trim().is_empty() {
        return None;
    }
    serde_json::from_str::<WorkspaceConfigDto>(text).ok()
}

fn parse_layers_dto(layers: &[loglayer_protocol::LayerDto]) -> Result<(Vec<LayerSpec>, String), RpcError> {
    let value = serde_json::to_value(layers)
        .map_err(|e| RpcError::invalid_input(format!("invalid layers: {e}")))?;
    let parsed = parse_layers(&value)
        .map_err(|e| map_core_error(e, "").with_context("stage", "layers"))?;
    let canonical = serde_json::to_string(&value).unwrap_or_else(|_| "[]".into());
    Ok((parsed, canonical))
}

fn direction_str(direction: NavigationDirection) -> &'static str {
    match direction {
        NavigationDirection::Next => "next",
        NavigationDirection::Prev => "prev",
    }
}

fn normalize_mode(mode: SearchMode) -> String {
    mode.as_str().to_string()
}

fn snapshot_with_revision(state: &AppState) -> (u64, RpcResult) {
    let snapshot = state.workspace_snapshot();
    (snapshot.workspace_revision, RpcResult::Snapshot { snapshot })
}

async fn run_actor(
    state: Arc<AppState>,
    mut rx: mpsc::Receiver<HostMsg>,
    tx: mpsc::Sender<HostMsg>,
) {
    let mut workspace_epoch: u64 = 1;
    while let Some(msg) = rx.recv().await {
        match msg {
            HostMsg::Snapshot { reply } => {
                let _ = reply.send(Ok(state.workspace_snapshot()));
            }
            HostMsg::Call {
                request_id,
                expected_revision,
                command,
                cancel,
                reply,
            } => {
                if let Some(expected) = expected_revision {
                    let current = state.workspace_revision();
                    if expected != current {
                        let _ = reply.send(Err(RpcError::conflict(
                            "workspace revision mismatch",
                        )
                        .with_request_id(&request_id)
                        .with_context("expectedRevision", expected.to_string())
                        .with_context("currentRevision", current.to_string())));
                        continue;
                    }
                }
                if cancel.is_cancelled() {
                    let _ = reply
                        .send(Err(RpcError::cancelled("cancelled").with_request_id(&request_id)));
                    continue;
                }
                dispatch_mutation(
                    &state,
                    &tx,
                    &mut workspace_epoch,
                    request_id,
                    command,
                    cancel,
                    reply,
                )
                .await;
            }
            HostMsg::CommitOpen {
                workspace_epoch: open_epoch,
                open_request_id,
                file_id,
                session,
                duration_ms,
                reply,
            } => {
                let pending_matches = {
                    let mut pending = state.pending_opens.lock().unwrap();
                    let matches = pending
                        .get(&file_id)
                        .map(|entry| entry.request_id == open_request_id)
                        .unwrap_or(false);
                    if matches {
                        pending.remove(&file_id);
                    }
                    matches
                };
                if !pending_matches {
                    cleanup_failed_open(&session);
                    let error = RpcError::cancelled("open cancelled")
                        .with_context("fileId", &file_id);
                    emit_operation_error(&state, &file_id, "indexing", &error);
                    let _ = reply.send(Err(error));
                    continue;
                }
                if open_epoch != workspace_epoch {
                    cleanup_failed_open(&session);
                    let error = RpcError::stale(
                        "workspace changed while opening file",
                    )
                    .with_context("fileId", &file_id);
                    emit_operation_error(&state, &file_id, "indexing", &error);
                    let _ = reply.send(Err(error));
                    continue;
                }
                let source_parent = session
                    .source_path
                    .parent()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| PathBuf::from("."));
                state.set_workspace_dir(source_parent);
                let snapshot = session.to_file_snapshot(&file_id);
                let local_path = Some(session.source_path.to_string_lossy().to_string());
                let previous = state
                    .sessions
                    .lock()
                    .unwrap()
                    .insert(file_id.clone(), Arc::new(Mutex::new(session)));
                if let Some(previous) = previous {
                    cancel_session_jobs(&previous);
                }
                state.record_stage_timing(
                    "index",
                    Some(&file_id),
                    std::time::Duration::from_millis(duration_ms),
                );
                let revision = state.bump_workspace_revision();
                state.emit_rpc_event(loglayer_protocol::RpcEventKind::FileLoaded {
                    file: snapshot.clone(),
                    local_path,
                });
                let _ = reply.send(Ok((revision, RpcResult::FileInfo { file: snapshot })));
            }
            HostMsg::CommitEncoding {
                file_id,
                session_arc,
                job_seq,
                generation,
                new_source,
                plan,
                json_info,
                new_generation,
                cancel,
                reply,
            } => {
                if cancel.is_cancelled() {
                    settle_aborted_encoding_job(&state, &file_id, &session_arc, job_seq);
                    let _ = reply.send(Err(RpcError::cancelled("cancelled")
                        .with_context("fileId", &file_id)));
                    continue;
                }
                let sessions_guard = state.sessions.lock().unwrap();
                let current = sessions_guard
                    .get(&file_id)
                    .map(|current| Arc::ptr_eq(current, &session_arc))
                    .unwrap_or(false);
                if !current {
                    let _ = reply.send(Err(RpcError::stale("file session closed")
                        .with_context("fileId", &file_id)));
                    continue;
                }
                let mut session = session_arc.lock().unwrap();
                if session.job_seq != job_seq {
                    let _ = reply.send(Err(RpcError::stale("encoding job superseded")
                        .with_context("fileId", &file_id)));
                    continue;
                }
                if session.generation != generation {
                    drop(session);
                    drop(sessions_guard);
                    settle_aborted_encoding_job(&state, &file_id, &session_arc, job_seq);
                    let _ = reply.send(Err(RpcError::stale("source version changed")
                        .with_context("fileId", &file_id)));
                    continue;
                }
                let previous_watch_state = session.watch_state;
                session.source = Arc::new(new_source);
                session.set_json_info(json_info);
                session.replace_result(Arc::new(plan));
                session.time_summaries = empty_time_summary_cache();
                // 新源版本生效前失效任何在途旧源监视任务，避免迟到提交覆盖新源。
                session.watch_job_seq += 1;
                if let Some(previous) = session.watch_cancel.take() {
                    previous.cancel();
                }
                session.watch_state = if session.compressed {
                    WatchState::Unavailable
                } else {
                    WatchState::Ready
                };
                session.verified_append_meta = None;
                session.stats_cache = None;
                session.generation = new_generation;
                session.revision += 1;
                session.sequence += 1;
                session.active_cancel = None;
                let snapshot = session.to_file_snapshot(&file_id);
                let local_path = Some(session.source_path.to_string_lossy().to_string());
                let visible_len = session.visible_len();
                let match_count = session.match_len() as u64;
                let watch_status = (previous_watch_state == WatchState::Updating)
                    .then(|| session.watch_status(&file_id));
                let display_layout = session.display_layout();
                drop(session);
                drop(sessions_guard);
                let revision = state.bump_workspace_revision();
                state.emit_rpc_event(loglayer_protocol::RpcEventKind::FileLoaded {
                    file: snapshot,
                    local_path,
                });
                if let Some(status) = watch_status {
                    state.emit_rpc_event(loglayer_protocol::RpcEventKind::FileWatchUpdated {
                        status,
                    });
                }
                emit_counts_events(
                    &state,
                    &file_id,
                    visible_len,
                    match_count,
                    display_layout,
                    revision,
                );
                spawn_stats_job(&state, file_id.clone(), session_arc.clone());
                let _ = reply.send(Ok((revision, RpcResult::Ack { ok: true })));
            }
            HostMsg::CommitPlan {
                file_id,
                session_arc,
                job_seq,
                generation,
                layers,
                layers_json,
                search,
                plan,
                cache_key,
                computed_here,
                duration_ms,
                cancel,
                reply,
            } => {
                if cancel.is_cancelled() {
                    release_active_cancel_if_current(&session_arc, job_seq);
                    let _ = reply.send(Err(RpcError::cancelled("cancelled")
                        .with_context("fileId", &file_id)));
                    continue;
                }
                let sessions_guard = state.sessions.lock().unwrap();
                let current = sessions_guard
                    .get(&file_id)
                    .map(|current| Arc::ptr_eq(current, &session_arc))
                    .unwrap_or(false);
                if !current {
                    let _ = reply.send(Err(RpcError::stale("file session closed")
                        .with_context("fileId", &file_id)));
                    continue;
                }
                let mut session = session_arc.lock().unwrap();
                if session.job_seq != job_seq {
                    let _ = reply.send(Err(RpcError::cancelled("superseded by newer request")
                        .with_context("fileId", &file_id)));
                    continue;
                }
                if session.generation != generation || session.source.generation != generation {
                    // 该任务仍是当前请求任务（栅栏仅因源版本变化失败），释放遗留的取消令牌。
                    session.active_cancel = None;
                    let _ = reply.send(Err(RpcError::stale("source version changed")
                        .with_context("fileId", &file_id)));
                    continue;
                }
                if let Err(error) = ensure_source_baseline_for_read(&mut session, &file_id) {
                    // 计算期间磁盘源被替换/原地改写：丢弃基于旧索引得到的计划，不写会话/计划缓存。
                    session.active_cancel = None;
                    let _ = reply.send(Err(error));
                    continue;
                }
                let is_search = search
                    .as_ref()
                    .map(|cfg| !cfg.query.is_empty())
                    .unwrap_or(false);
                session.install_layers(layers, layers_json);
                session.search_config = search;
                session.replace_result(plan.clone());
                session.active_cancel = None;
                let visible_len = session.visible_len();
                let match_count = session.match_len() as u64;
                let display_layout = session.display_layout();
                drop(session);
                if let Some(key) = cache_key {
                    state.plan_cache.lock().unwrap().insert(key, plan);
                }
                drop(sessions_guard);
                if computed_here {
                    state.computed_count.fetch_add(1, Ordering::Relaxed);
                }
                state.record_stage_timing(
                    if is_search { "search" } else { "filter" },
                    Some(&file_id),
                    std::time::Duration::from_millis(duration_ms),
                );
                state.record_cache_source(
                    if is_search { "search" } else { "pipeline" },
                    !computed_here,
                );
                let revision = state.bump_workspace_revision();
                state.emit_rpc_event(loglayer_protocol::RpcEventKind::OperationStatusChanged {
                    file_id: file_id.clone(),
                    status: "ready".into(),
                    percent: 100,
                });
                state.emit_rpc_event(loglayer_protocol::RpcEventKind::PipelineFinished {
                    file_id: file_id.clone(),
                    visible_len,
                    match_count,
                    revision,
                    display_layout,
                });
                spawn_stats_job(&state, file_id.clone(), session_arc.clone());
                let _ = reply.send(Ok((revision, RpcResult::Ack { ok: true })));
            }
            HostMsg::CommitWatch {
                file_id,
                session_arc,
                snapshot,
                refresh,
                meta,
                watch_job_seq,
                reply,
            } => {
                let sessions_guard = state.sessions.lock().unwrap();
                let current = sessions_guard
                    .get(&file_id)
                    .map(|current| Arc::ptr_eq(current, &session_arc))
                    .unwrap_or(false);
                if !current {
                    let _ = reply.send(Err(RpcError::stale("file session closed")
                        .with_context("fileId", &file_id)));
                    continue;
                }
                let mut session = session_arc.lock().unwrap();
                let committed =
                    watch::try_commit_refresh(&mut session, &snapshot, refresh, meta, watch_job_seq);
                if !committed {
                    drop(session);
                    drop(sessions_guard);
                    // 栅栏拒绝（视图任务/源版本推进）时若该监视任务仍属当前任务，
                    // 必须恢复 ready 并清理监视取消令牌，避免状态永久停留在 updating。
                    restore_watch_ready_after_failure(&state, &file_id, &snapshot, watch_job_seq);
                    let status = state
                        .get_session(&file_id)
                        .map(|arc| arc.lock().unwrap().watch_status(&file_id))
                        .unwrap_or_else(|| unavailable_watch_status(&file_id, &snapshot));
                    let _ = reply.send(Ok((
                        state.workspace_revision(),
                        RpcResult::FileWatch { status },
                    )));
                    continue;
                }
                session.stats_cache = None;
                let status = session.watch_status(&file_id);
                let visible_len = session.visible_len();
                let match_count = session.match_len() as u64;
                let display_layout = session.display_layout();
                drop(session);
                drop(sessions_guard);
                let revision = state.bump_workspace_revision();
                state.emit_rpc_event(loglayer_protocol::RpcEventKind::FileWatchUpdated {
                    status: status.clone(),
                });
                emit_counts_events(
                    &state,
                    &file_id,
                    visible_len,
                    match_count,
                    display_layout,
                    revision,
                );
                spawn_stats_job(&state, file_id.clone(), session_arc.clone());
                let _ = reply.send(Ok((revision, RpcResult::FileWatch { status })));
            }
        }
    }
}

fn emit_operation_error(
    state: &AppState,
    file_id: &str,
    operation: &str,
    error: &RpcError,
) {
    state.emit_rpc_event(loglayer_protocol::RpcEventKind::OperationError {
        file_id: file_id.to_string(),
        operation: operation.to_string(),
        error: error.clone(),
    });
}

fn emit_counts_events(
    state: &AppState,
    file_id: &str,
    visible_len: u64,
    match_count: u64,
    display_layout: DisplayLayout,
    revision: u64,
) {
    state.emit_rpc_event(loglayer_protocol::RpcEventKind::OperationStatusChanged {
        file_id: file_id.to_string(),
        status: "ready".into(),
        percent: 100,
    });
    state.emit_rpc_event(loglayer_protocol::RpcEventKind::PipelineFinished {
        file_id: file_id.to_string(),
        visible_len,
        match_count,
        revision,
        display_layout,
    });
}

/// 提交视图/装饰层/源变化后异步重算图层统计并发布 `StatsFinished`；
/// `stats_seq` 栅栏 + 协作式取消令牌 + 会话身份/源基线栅栏确保过期任务不发布，
/// 最终校验与事件发送在同一会话锁内原子完成，消除释放锁后再发送的竞态窗口。
/// 命中已完成缓存时跳过全文件扫描，但仍推进 seq/令牌并走同一最终发布栅栏。
enum StatsJobInput {
    Cached,
    Compute {
        source: Arc<SourceFile>,
        layers: Vec<LayerSpec>,
        search: Option<SearchConfig>,
    },
}

enum StatsJobOutcome {
    Cached,
    Computed(BTreeMap<String, loglayer_core::stats::LayerStats>),
}

#[cfg(test)]
async fn wait_publish_gate_for_test(file_id: &str) {
    let file_id = file_id.to_string();
    let _ = tokio::task::spawn_blocking(move || stats_test_hook::wait_publish_gate(&file_id)).await;
}

fn spawn_stats_job(state: &Arc<AppState>, file_id: String, session_arc: Arc<Mutex<Session>>) {
    let Some(current_arc) = state.get_session(&file_id) else {
        return;
    };
    if !Arc::ptr_eq(&current_arc, &session_arc) {
        return;
    }
    let (stats_seq, job_key, cancel_token, input) = {
        let mut session = session_arc.lock().unwrap();
        if session.source_baseline_state() == SourceBaselineState::Stale {
            return;
        }
        if let Some(previous) = session.stats_cancel.take() {
            previous.cancel();
        }
        session.stats_seq += 1;
        let cancel_token = CancelToken::new();
        session.stats_cancel = Some(cancel_token.clone());
        let job_key = loglayer_core::stats::stats_input_key(
            &session.source,
            session.layers(),
            session.search_config.as_ref(),
        );
        let hit = session
            .stats_cache
            .as_ref()
            .is_some_and(|entry| entry.key == job_key);
        let input = if hit {
            StatsJobInput::Cached
        } else {
            StatsJobInput::Compute {
                source: session.source.clone(),
                layers: session.layers().to_vec(),
                search: session.search_config.clone(),
            }
        };
        (session.stats_seq, job_key, cancel_token, input)
    };
    #[cfg(test)]
    if !matches!(&input, StatsJobInput::Cached) {
        stats_test_hook::record_compute(&file_id);
    }
    let state_for_job = state.clone();
    #[cfg(test)]
    let file_id_for_gate = file_id.clone();
    tokio::spawn(async move {
        #[cfg(test)]
        let _done_guard = stats_test_hook::done_guard(&file_id, stats_seq);
        let outcome = match input {
            StatsJobInput::Cached => StatsJobOutcome::Cached,
            StatsJobInput::Compute {
                source,
                layers,
                search,
            } => {
                let token_for_scan = cancel_token.clone();
                let computed = tokio::task::spawn_blocking(move || {
                    loglayer_core::stats::compute_layer_stats_with_cancel(
                        &source,
                        &layers,
                        search.as_ref(),
                        Some(&token_for_scan),
                    )
                })
                .await;
                match computed {
                    Ok(Ok(stats)) => StatsJobOutcome::Computed(stats),
                    _ => return,
                }
            }
        };
        #[cfg(test)]
        wait_publish_gate_for_test(&file_id_for_gate).await;
        finish_stats_job(
            state_for_job,
            file_id,
            session_arc,
            stats_seq,
            job_key,
            cancel_token,
            outcome,
        )
        .await;
    });
}

/// 命中/未命中共用的最终栅栏：会话身份/ptr_eq → 锁内 stats_seq → 源基线 → 令牌 →
/// 当前输入键与缓存匹配 → 锁内发布/写缓存 → 清空本次令牌（seq 匹配路径）。
async fn finish_stats_job(
    state: Arc<AppState>,
    file_id: String,
    session_arc: Arc<Mutex<Session>>,
    stats_seq: u64,
    job_key: loglayer_core::stats::StatsInputKey,
    cancel_token: CancelToken,
    outcome: StatsJobOutcome,
) {
    let Some(current_arc) = state.get_session(&file_id) else {
        return;
    };
    if !Arc::ptr_eq(&current_arc, &session_arc) {
        return;
    }
    let mut session = current_arc.lock().unwrap();
    // 先校验 stats_seq 栅栏：不匹配直接丢弃，且不得改动后来任务安装的取消令牌。
    if session.stats_seq != stats_seq {
        return;
    }
    if session.source_baseline_state() == SourceBaselineState::Stale {
        return;
    }
    if cancel_token.is_cancelled() {
        session.stats_cancel = None;
        return;
    }
    let current_key = loglayer_core::stats::stats_input_key(
        &session.source,
        session.layers(),
        session.search_config.as_ref(),
    );
    if current_key != job_key {
        session.stats_cancel = None;
        return;
    }
    let stats: BTreeMap<String, LayerStatsDto> = match outcome {
        StatsJobOutcome::Computed(stats) => {
            let stats = stats
                .into_iter()
                .map(|(id, item)| {
                    (
                        id,
                        LayerStatsDto {
                            count: item.count,
                            distribution: item.distribution,
                        },
                    )
                })
                .collect::<BTreeMap<_, _>>();
            session.stats_cache = Some(crate::state::StatsCacheEntry {
                key: job_key,
                stats: stats.clone(),
            });
            stats
        }
        StatsJobOutcome::Cached => {
            let Some(entry) = session.stats_cache.as_ref() else {
                session.stats_cancel = None;
                return;
            };
            if entry.key != job_key {
                session.stats_cancel = None;
                return;
            }
            entry.stats.clone()
        }
    };
    // 持有会话锁发送事件：emit_rpc_event 仅原子计数 + 无锁 broadcast send，不获取会话锁/不阻塞。
    state.emit_rpc_event(loglayer_protocol::RpcEventKind::StatsFinished {
        file_id,
        stats,
    });
    // 仅当仍持有当前会话锁且 stats_seq 未变化（已在上方校验）时清空本次令牌；
    // 新任务安装令牌前必须取得同一锁并递增 stats_seq，因此不会误清并发安装的新令牌。
    session.stats_cancel = None;
}

/// 校验访问白名单并返回展开 `~` 后的实际路径：判定与执行必须使用同一路径。/// 校验访问白名单并返回展开 `~` 后的实际路径：判定与执行必须使用同一路径。
fn resolve_allowed_path(state: &AppState, raw: &str) -> Result<PathBuf, RpcError> {
    if !state.path_allowed(raw) {
        return Err(RpcError::unauthorized("path is outside allowed roots"));
    }
    Ok(crate::expand_tilde(raw))
}

fn resolve_allowed_folder(
    state: &AppState,
    folder_path: Option<&str>,
) -> Result<Option<String>, RpcError> {
    let Some(folder) = folder_path.filter(|s| !s.trim().is_empty()) else {
        return Ok(None);
    };
    let resolved = resolve_allowed_path(state, folder)?;
    Ok(Some(resolved.to_string_lossy().to_string()))
}

/// 仅同步工作区目录上下文（供按 folder_path 的文档读写使用），不视为工作区切换，
/// 不递增 epoch/不发 workspaceOpened 事件；避免打开新目录文件时误清理当前 UI 会话。
fn sync_workspace_context(state: &AppState, folder_path: Option<&str>) {
    let Some(folder) = folder_path.filter(|s| !s.trim().is_empty()) else {
        return;
    };
    state.workspace_root_for(Some(folder));
}

/// 显式切换工作区：递增 epoch（丢弃切换前在途 open 提交）并通知订阅者。
fn switch_workspace(
    state: &AppState,
    folder_path: &str,
    workspace_epoch: &mut u64,
) -> Result<u64, RpcError> {
    if folder_path.trim().is_empty() {
        return Err(RpcError::invalid_input("folderPath is required"));
    }
    let resolved_folder = resolve_allowed_path(state, folder_path)?
        .to_string_lossy()
        .to_string();
    *workspace_epoch += 1;
    state.workspace_root_for(Some(&resolved_folder));
    let revision = state.bump_workspace_revision();
    if let Some(descriptor) = state.workspace_descriptor() {
        state.emit_rpc_event(loglayer_protocol::RpcEventKind::WorkspaceOpened {
            workspace: descriptor,
            local_path: Some(resolved_folder),
        });
    }
    Ok(revision)
}

#[allow(clippy::too_many_arguments)]
async fn dispatch_mutation(
    state: &Arc<AppState>,
    host_tx: &mpsc::Sender<HostMsg>,
    workspace_epoch: &mut u64,
    request_id: String,
    command: RpcCommand,
    cancel: CancelToken,
    reply: oneshot::Sender<HostResult>,
) {
    match command {
        RpcCommand::Ping => {
            let revision = state.workspace_revision();
            let _ = reply.send(Ok((
                revision,
                RpcResult::Pong {
                    version: env!("CARGO_PKG_VERSION").to_string(),
                    protocol_version: RPC_PROTOCOL_VERSION,
                },
            )));
        }
        RpcCommand::GetSnapshot => {
            let (revision, result) = snapshot_with_revision(state);
            let _ = reply.send(Ok((revision, result)));
        }
        RpcCommand::OpenWorkspace { folder_path } => {
            match switch_workspace(state, &folder_path, workspace_epoch) {
                Ok(revision) => {
                    let _ = reply.send(Ok((revision, RpcResult::Ack { ok: true })));
                }
                Err(error) => {
                    let _ = reply.send(Err(error.with_request_id(&request_id)));
                }
            }
        }
        RpcCommand::OpenFile {
            file_id,
            path,
            encoding,
        } => {
            if file_id.trim().is_empty() || path.trim().is_empty() {
                let _ = reply.send(Err(RpcError::invalid_input(
                    "fileId and path are required",
                )
                .with_request_id(&request_id)));
                return;
            }
            let resolved_path = match resolve_allowed_path(state, &path) {
                Ok(path) => path,
                Err(error) => {
                    let _ = reply.send(Err(error.with_request_id(&request_id)));
                    return;
                }
            };
            let path = resolved_path.to_string_lossy().to_string();
            let epoch = *workspace_epoch;
            let open_request_id = request_id.clone();
            let open_cancel = register_pending_open(state, &file_id, &open_request_id);
            let emitter = ProgressEmitter::new(state.clone(), file_id.clone(), "indexing");
            let state_for_job = state.clone();
            let state_for_pending = state.clone();
            let tx = host_tx.clone();
            let job_request_id = request_id.clone();
            tokio::spawn(async move {
                let file_id_for_open = file_id.clone();
                let open_started = Instant::now();
                let emitter_for_open = emitter.clone();
                let joined = tokio::task::spawn_blocking(move || {
                    let progress_emitter = emitter_for_open;
                    let progress = move |pct: u32| progress_emitter.emit_percent(pct as u64);
                    Session::open_with_progress(
                        &state_for_job,
                        &file_id_for_open,
                        &path,
                        encoding.as_deref(),
                        Some(&progress),
                    )
                })
                .await;
                let duration_ms = open_started.elapsed().as_millis() as u64;
                if cancel.is_cancelled() || open_cancel.is_cancelled() {
                    if let Ok(Ok(session)) = &joined {
                        cleanup_failed_open(session);
                    }
                    clear_pending_open(&state_for_pending, &file_id, &open_request_id);
                    let error = RpcError::cancelled("cancelled")
                        .with_request_id(&job_request_id)
                        .with_context("fileId", &file_id);
                    emit_operation_error(&state_for_pending, &file_id, "indexing", &error);
                    let _ = reply.send(Err(error));
                    return;
                }
                match joined {
                    Ok(Ok(session)) => {
                        let _ = tx
                            .send(HostMsg::CommitOpen {
                                workspace_epoch: epoch,
                                open_request_id,
                                file_id,
                                session,
                                duration_ms,
                                reply,
                            })
                            .await;
                    }
                    Ok(Err(error)) => {
                        clear_pending_open(&state_for_pending, &file_id, &open_request_id);
                        let error = map_core_error(error, &job_request_id)
                            .with_context("fileId", &file_id);
                        emit_operation_error(&state_for_pending, &file_id, "indexing", &error);
                        let _ = reply.send(Err(error));
                    }
                    Err(error) => {
                        clear_pending_open(&state_for_pending, &file_id, &open_request_id);
                        let error = RpcError::internal(format!(
                            "open job failed: {error}"
                        ))
                        .with_request_id(&job_request_id);
                        emit_operation_error(&state_for_pending, &file_id, "indexing", &error);
                        let _ = reply.send(Err(error));
                    }
                }
            });
        }
        RpcCommand::CloseFile { file_id } => {
            let pending_cancelled = {
                let mut pending = state.pending_opens.lock().unwrap();
                match pending.remove(&file_id) {
                    Some(entry) => {
                        entry.cancel.cancel();
                        true
                    }
                    None => false,
                }
            };
            let removed = take_session_cancel(state, &file_id);
            if removed.is_some() {
                let revision = state.bump_workspace_revision();
                state.emit_rpc_event(loglayer_protocol::RpcEventKind::FileClosed {
                    file_id: file_id.clone(),
                });
                let _ = reply.send(Ok((revision, RpcResult::Ack { ok: true })));
            } else if pending_cancelled {
                let _ = reply.send(Ok((
                    state.workspace_revision(),
                    RpcResult::Ack { ok: true },
                )));
            } else {
                let _ = reply.send(Ok((
                    state.workspace_revision(),
                    RpcResult::Ack { ok: false },
                )));
            }
        }
        RpcCommand::ListOpenFiles => {
            let mut file_ids: Vec<String> = state.sessions.lock().unwrap().keys().cloned().collect();
            file_ids.sort();
            let _ = reply.send(Ok((state.workspace_revision(), RpcResult::OpenFiles { file_ids })));
        }
        RpcCommand::GetFileInfo { file_id } => match state.file_snapshot_checked(&file_id) {
            Ok(Some(file)) => {
                let _ = reply.send(Ok((
                    state.workspace_revision(),
                    RpcResult::FileInfo { file },
                )));
            }
            Ok(None) => {
                let _ = reply.send(Err(RpcError::not_found("file is not open")
                    .with_request_id(&request_id)
                    .with_context("fileId", &file_id)));
            }
            Err(error) => {
                let _ = reply.send(Err(error.with_request_id(&request_id)));
            }
        },
        RpcCommand::SetFileEncoding { file_id, encoding } => {
            let Some(session_arc) = state.get_session(&file_id) else {
                let _ = reply.send(Err(RpcError::not_found("file is not open")
                    .with_request_id(&request_id)
                    .with_context("fileId", &file_id)));
                return;
            };
            let (job_seq, token, source, layers, search, generation) = {
                let mut session = session_arc.lock().unwrap();
                session.job_seq += 1;
                let job_seq = session.job_seq;
                // 复用该请求的取消令牌：RPC Cancel/连接关闭必须能取消编码切换并阻止提交。
                let token = cancel.clone();
                if let Some(previous) = session.active_cancel.replace(token.clone()) {
                    previous.cancel();
                }
                session.watch_job_seq += 1;
                if let Some(previous) = session.watch_cancel.take() {
                    previous.cancel();
                }
                (
                    job_seq,
                    token,
                    session.source.clone(),
                    session.layers().to_vec(),
                    session.search_config.clone(),
                    session.generation,
                )
            };
            let new_generation = state.generation.fetch_add(1, Ordering::SeqCst) + 1;
            let state_for_job = state.clone();
            let tx = host_tx.clone();
            let job_request_id = request_id.clone();
            let requested = if encoding.is_empty() || encoding == "auto" {
                None
            } else {
                Some(encoding)
            };
            tokio::spawn(async move {
                let cancel_for_job = token.clone();
                let layers_for_job = layers.clone();
                let search_for_job = search.clone();
                let computed = tokio::task::spawn_blocking(move || {
                    let new_source = SourceFile::open_validated(
                        &source.path,
                        &source.source_path,
                        source.compressed,
                        requested.as_deref(),
                        new_generation,
                        None,
                        None,
                    )?
                    .source;
                    let plan = compute_plan_with_summaries_and_progress(
                        &new_source,
                        &layers_for_job,
                        search_for_job.as_ref(),
                        Some(&cancel_for_job),
                        None,
                        None,
                    )?;
                    let json_info = detect_json_lines(new_source.json_sample_lines(200));
                    Ok::<_, CoreError>((new_source, plan, json_info))
                })
                .await;
                match computed {
                    Ok(Ok((new_source, plan, json_info))) => {
                        let _ = tx
                            .send(HostMsg::CommitEncoding {
                                file_id,
                                session_arc,
                                job_seq,
                                generation,
                                new_source,
                                plan,
                                json_info,
                                new_generation,
                                cancel: token.clone(),
                                reply,
                            })
                            .await;
                    }
                    Ok(Err(error)) => {
                        settle_aborted_encoding_job(
                            &state_for_job,
                            &file_id,
                            &session_arc,
                            job_seq,
                        );
                        let _ = reply.send(Err(map_core_error(error, &job_request_id)
                            .with_context("fileId", &file_id)));
                    }
                    Err(error) => {
                        settle_aborted_encoding_job(
                            &state_for_job,
                            &file_id,
                            &session_arc,
                            job_seq,
                        );
                        let _ = reply.send(Err(RpcError::internal(format!(
                            "encoding job failed: {error}"
                        ))
                        .with_request_id(&job_request_id)));
                    }
                }
            });
        }
        RpcCommand::ApplyView {
            file_id,
            layers,
            search,
        } => {
            let Some(session_arc) = state.get_session(&file_id) else {
                let _ = reply.send(Err(RpcError::not_found("file is not open")
                    .with_request_id(&request_id)
                    .with_context("fileId", &file_id)));
                return;
            };
            let (parsed_layers, layers_json) = match parse_layers_dto(&layers) {
                Ok(value) => value,
                Err(error) => {
                    let _ = reply.send(Err(error.with_request_id(&request_id)));
                    return;
                }
            };
            let search_config = search.as_ref().map(|cfg| SearchConfig {
                query: cfg.query.clone(),
                regex: cfg.regex,
                case_sensitive: cfg.case_sensitive,
                whole_word: cfg.whole_word,
                mode: normalize_mode(cfg.mode),
                include_hidden: cfg.include_hidden,
            });
            let search_dto = search.as_ref().map(|cfg| SearchConfigDto {
                query: cfg.query.clone(),
                regex: cfg.regex,
                case_sensitive: cfg.case_sensitive,
                whole_word: cfg.whole_word,
                mode: cfg.mode,
                include_hidden: cfg.include_hidden,
            });
            // 计划结果（原始匹配集）与 include_hidden 无关；开关只影响会话有效匹配层，
            // 缓存键排除该字段以便切换“搜索折叠行”直接命中计划缓存而不重扫大文件。
            let search_key = search_dto
                .as_ref()
                .map(|cfg| {
                    let mut key_cfg = cfg.clone();
                    key_cfg.include_hidden = false;
                    serde_json::to_string(&key_cfg).unwrap_or_default()
                })
                .unwrap_or_else(|| "null".into());
            spawn_plan_job(
                state,
                host_tx,
                request_id,
                file_id,
                session_arc,
                parsed_layers,
                layers_json,
                search_config,
                search_key,
                search_dto,
                cancel,
                reply,
            );
        }
        RpcCommand::Search {
            file_id,
            query,
            regex,
            case_sensitive,
            whole_word,
            mode,
        } => {
            let Some(session_arc) = state.get_session(&file_id) else {
                let _ = reply.send(Err(RpcError::not_found("file is not open")
                    .with_request_id(&request_id)
                    .with_context("fileId", &file_id)));
                return;
            };
            let (layers, layers_json) = {
                let session = session_arc.lock().unwrap();
                (session.layers().to_vec(), session.layers_json().to_string())
            };
            let search_config = if query.is_empty() {
                None
            } else {
                Some(SearchConfig {
                    query: query.clone(),
                    regex,
                    case_sensitive,
                    whole_word,
                    mode: normalize_mode(mode),
                    // 旧 Search 命令无开关字段，保持历史语义（包含隐藏匹配）
                    include_hidden: true,
                })
            };
            let search_key = format!(
                "q={query}|re={regex}|cs={case_sensitive}|ww={whole_word}|m={}|ih=true",
                normalize_mode(mode)
            );
            spawn_plan_job(
                state,
                host_tx,
                request_id,
                file_id,
                session_arc,
                layers,
                layers_json,
                search_config,
                search_key,
                None,
                cancel,
                reply,
            );
        }
        RpcCommand::SetDecorations { file_id, layers } => {
            let Some(session_arc) = state.get_session(&file_id) else {
                let _ = reply.send(Err(RpcError::not_found("file is not open")
                    .with_request_id(&request_id)
                    .with_context("fileId", &file_id)));
                return;
            };
            let (parsed_layers, layers_json) = match parse_layers_dto(&layers) {
                Ok(value) => value,
                Err(error) => {
                    let _ = reply.send(Err(error.with_request_id(&request_id)));
                    return;
                }
            };
            let (visible_len, match_count, display_layout) = {
                let mut session = session_arc.lock().unwrap();
                if let Err(error) = ensure_source_baseline_for_read(&mut session, &file_id) {
                    let _ = reply.send(Err(error.with_request_id(&request_id)));
                    return;
                }
                session.install_layers(parsed_layers, layers_json);
                (
                    session.visible_len(),
                    session.match_len() as u64,
                    session.display_layout(),
                )
            };
            let revision = state.bump_workspace_revision();
            emit_counts_events(
                state,
                &file_id,
                visible_len,
                match_count,
                display_layout,
                revision,
            );
            spawn_stats_job(state, file_id.clone(), session_arc.clone());
            let _ = reply.send(Ok((revision, RpcResult::Ack { ok: true })));
        }
        RpcCommand::ToggleBookmark {
            file_id,
            line_index,
        } => {
            let Some(session_arc) = state.get_session(&file_id) else {
                let _ = reply.send(Err(RpcError::not_found("file is not open")
                    .with_request_id(&request_id)
                    .with_context("fileId", &file_id)));
                return;
            };
            let (bookmarks, revision, changed) = {
                let mut session = session_arc.lock().unwrap();
                if let Err(error) = ensure_source_baseline_for_read(&mut session, &file_id) {
                    let _ = reply.send(Err(error.with_request_id(&request_id)));
                    return;
                }
                let mut changed = false;
                if let Some(idx) = session.valid_bookmark_index(line_index) {
                    if let Some(key) = session.bookmark_key_for_line(idx) {
                        session.bookmarks.remove(&key);
                        session.bookmark_anchors.remove(&key);
                        state.save_bookmarks(&session.source_path, &session.bookmarks);
                        state.save_bookmark_anchors(
                            &session.source_path,
                            &session.bookmark_anchors,
                        );
                        changed = true;
                    } else if session.prepare_bookmark_insert(idx) {
                        let anchor = session.anchor_for_line(idx);
                        session.bookmarks.insert(idx, String::new());
                        if let Some(anchor) = anchor {
                            session.bookmark_anchors.insert(idx, anchor);
                        } else {
                            session.bookmark_anchors.remove(&idx);
                        }
                        state.save_bookmarks(&session.source_path, &session.bookmarks);
                        state.save_bookmark_anchors(
                            &session.source_path,
                            &session.bookmark_anchors,
                        );
                        changed = true;
                    }
                }
                let revision = if changed {
                    state.bump_workspace_revision()
                } else {
                    state.workspace_revision()
                };
                (session.bookmarks_dto(), revision, changed)
            };
            if changed {
                state.emit_rpc_event(loglayer_protocol::RpcEventKind::BookmarksChanged {
                    file_id: file_id.clone(),
                    bookmarks: bookmarks.clone(),
                });
            }
            let _ = reply.send(Ok((revision, RpcResult::Bookmarks { bookmarks })));
        }
        RpcCommand::ClearBookmarks { file_id } => {
            let Some(session_arc) = state.get_session(&file_id) else {
                let _ = reply.send(Err(RpcError::not_found("file is not open")
                    .with_request_id(&request_id)
                    .with_context("fileId", &file_id)));
                return;
            };
            let (revision, changed) = {
                let mut session = session_arc.lock().unwrap();
                let changed = !session.bookmarks.is_empty();
                if changed {
                    session.bookmarks.clear();
                    session.bookmark_anchors.clear();
                    state.save_bookmarks(&session.source_path, &session.bookmarks);
                    state.save_bookmark_anchors(&session.source_path, &session.bookmark_anchors);
                }
                let revision = if changed {
                    state.bump_workspace_revision()
                } else {
                    state.workspace_revision()
                };
                (revision, changed)
            };
            if changed {
                state.emit_rpc_event(loglayer_protocol::RpcEventKind::BookmarksChanged {
                    file_id: file_id.clone(),
                    bookmarks: Vec::new(),
                });
            }
            let _ = reply.send(Ok((
                revision,
                RpcResult::Bookmarks {
                    bookmarks: Vec::new(),
                },
            )));
        }
        RpcCommand::UpdateBookmarkComment {
            file_id,
            line_index,
            comment,
        } => {
            let Some(session_arc) = state.get_session(&file_id) else {
                let _ = reply.send(Err(RpcError::not_found("file is not open")
                    .with_request_id(&request_id)
                    .with_context("fileId", &file_id)));
                return;
            };
            let (bookmarks, revision, changed) = {
                let mut session = session_arc.lock().unwrap();
                if let Err(error) = ensure_source_baseline_for_read(&mut session, &file_id) {
                    let _ = reply.send(Err(error.with_request_id(&request_id)));
                    return;
                }
                let mut changed = false;
                if let Some(idx) = session.valid_bookmark_index(line_index) {
                    if let Some(key) = session.bookmark_key_for_line(idx) {
                        if let Some(existing) = session.bookmarks.get_mut(&key) {
                            if *existing != comment {
                                *existing = comment;
                                changed = true;
                                state.save_bookmarks(&session.source_path, &session.bookmarks);
                                state.save_bookmark_anchors(
                                    &session.source_path,
                                    &session.bookmark_anchors,
                                );
                            }
                        }
                    }
                }
                let revision = if changed {
                    state.bump_workspace_revision()
                } else {
                    state.workspace_revision()
                };
                (session.bookmarks_dto(), revision, changed)
            };
            if changed {
                state.emit_rpc_event(loglayer_protocol::RpcEventKind::BookmarksChanged {
                    file_id: file_id.clone(),
                    bookmarks: bookmarks.clone(),
                });
            }
            let _ = reply.send(Ok((revision, RpcResult::Bookmarks { bookmarks })));
        }
        RpcCommand::PutWorkspaceState {
            folder_path,
            key,
            value,
        } => {
            let resolved_folder = match resolve_allowed_folder(state, folder_path.as_deref()) {
                Ok(folder) => folder,
                Err(error) => {
                    let _ = reply.send(Err(error.with_request_id(&request_id)));
                    return;
                }
            };
            sync_workspace_context(state, resolved_folder.as_deref());
            let ok = state.put_workspace_state(resolved_folder.as_deref(), &key, &value);
            if ok {
                let revision = state.bump_workspace_revision();
                state.emit_rpc_event(loglayer_protocol::RpcEventKind::WorkspaceChanged {
                    snapshot: state.workspace_snapshot(),
                });
                let _ = reply.send(Ok((revision, RpcResult::Ack { ok: true })));
            } else {
                let _ = reply.send(Err(RpcError::invalid_input("workspace is not selected")
                    .with_request_id(&request_id)));
            }
        }
        RpcCommand::PutWorkspaceFiles { folder_path, files } => {
            let resolved_folder = match resolve_allowed_folder(state, folder_path.as_deref()) {
                Ok(folder) => folder,
                Err(error) => {
                    let _ = reply.send(Err(error.with_request_id(&request_id)));
                    return;
                }
            };
            sync_workspace_context(state, resolved_folder.as_deref());
            let ok = state.put_workspace_files(resolved_folder.as_deref(), files);
            if ok {
                let revision = state.bump_workspace_revision();
                let _ = reply.send(Ok((revision, RpcResult::Ack { ok: true })));
            } else {
                let _ = reply.send(Err(RpcError::invalid_input("workspace is not selected")
                    .with_request_id(&request_id)));
            }
        }
        RpcCommand::RemoveWorkspaceFile { folder_path, path } => {
            let resolved_folder = match resolve_allowed_folder(state, folder_path.as_deref()) {
                Ok(folder) => folder,
                Err(error) => {
                    let _ = reply.send(Err(error.with_request_id(&request_id)));
                    return;
                }
            };
            sync_workspace_context(state, resolved_folder.as_deref());
            let ok = state.remove_workspace_file(resolved_folder.as_deref(), &path);
            if ok {
                let revision = state.bump_workspace_revision();
                let _ = reply.send(Ok((revision, RpcResult::Ack { ok: true })));
            } else {
                let _ = reply.send(Err(RpcError::invalid_input("workspace is not selected")
                    .with_request_id(&request_id)));
            }
        }
        RpcCommand::SaveWorkspaceConfig { folder_path, config } => {
            let resolved_folder = match resolve_allowed_path(state, &folder_path) {
                Ok(path) => path.to_string_lossy().to_string(),
                Err(error) => {
                    let _ = reply.send(Err(error.with_request_id(&request_id)));
                    return;
                }
            };
            sync_workspace_context(state, Some(&resolved_folder));
            let config_json = serde_json::to_string(&config).unwrap_or_else(|_| "{}".into());
            let ok = state.save_workspace_config(&resolved_folder, &config_json);
            if ok {
                let revision = state.bump_workspace_revision();
                state.emit_rpc_event(loglayer_protocol::RpcEventKind::WorkspaceChanged {
                    snapshot: state.workspace_snapshot(),
                });
                let _ = reply.send(Ok((revision, RpcResult::Ack { ok: true })));
            } else {
                let _ = reply.send(Err(RpcError::invalid_input("invalid workspace config")
                    .with_request_id(&request_id)));
            }
        }
        RpcCommand::SetCacheConfig { cache_size_mb } => {
            let size = cache_size_mb.max(1);
            *state.cache_size_mb.lock().unwrap() = size;
            state
                .plan_cache
                .lock()
                .unwrap()
                .set_capacity_bytes(size.saturating_mul(1024 * 1024));
            let revision = state.bump_workspace_revision();
            let _ = reply.send(Ok((revision, RpcResult::Ack { ok: true })));
        }
        RpcCommand::ClearCache => {
            state.plan_cache.lock().unwrap().clear();
            let sessions: Vec<Arc<Mutex<Session>>> = state
                .sessions
                .lock()
                .unwrap()
                .values()
                .cloned()
                .collect();
            for session in sessions {
                // 先等待该会话在途级别统计扫描释放单飞锁，再清空缓存，
                // 避免扫描完成后回写缓存使清理后的下一次请求错误命中旧结果。
                let flight = match session.lock() {
                    Ok(guard) => guard.level_stats_lock.clone(),
                    Err(_) => continue,
                };
                let _flight_guard = flight.lock().await;
                if let Ok(mut guard) = session.lock() {
                    guard.time_summaries = empty_time_summary_cache();
                    guard.level_stats_cache = None;
                }
            }
            let revision = state.bump_workspace_revision();
            let _ = reply.send(Ok((revision, RpcResult::Ack { ok: true })));
        }
        RpcCommand::SetWorkerConfig { max_workers } => {
            match loglayer_core::parallel::configure_worker_limit(max_workers) {
                Ok(workers) => {
                    *state.max_workers.lock().unwrap() = workers;
                    let revision = state.bump_workspace_revision();
                    let _ = reply.send(Ok((revision, RpcResult::Ack { ok: true })));
                }
                Err(error) => {
                    let _ = reply.send(Err(map_core_error(error, &request_id)));
                }
            }
        }
        RpcCommand::CliOpenPaths { paths } => {
            *state.pending_cli_paths.lock().unwrap() = paths;
            let revision = state.bump_workspace_revision();
            let _ = reply.send(Ok((revision, RpcResult::Ack { ok: true })));
        }
        RpcCommand::Ready => {
            let pending: Vec<String> = std::mem::take(&mut *state.pending_cli_paths.lock().unwrap());
            let mut results = Vec::new();
            let mut opened_snapshots = Vec::new();
            let mut workspace_opened = false;
            for raw_path in pending {
                if !state.path_allowed(&raw_path) {
                    eprintln!("[CLI] Path outside allowed roots: {raw_path}");
                    results.push(ReadyItem {
                        path: raw_path,
                        file_id: String::new(),
                        ok: false,
                    });
                    continue;
                }
                let resolved = crate::expand_tilde(&raw_path);
                let path = resolved.to_string_lossy().to_string();
                if resolved.is_dir() {
                    *state.workspace_dir.lock().unwrap() = Some(resolved);
                    *workspace_epoch += 1;
                    workspace_opened = true;
                    results.push(ReadyItem {
                        path,
                        file_id: String::new(),
                        ok: true,
                    });
                    continue;
                }
                let file_id = format!("cli-{}", crate::simple_hash(&path));
                match Session::open(state, &file_id, &path, None) {
                    Ok(session) => {
                        if let Some(parent) = session.source_path.parent() {
                            state.set_workspace_dir(parent.to_path_buf());
                        }
                        let snapshot = session.to_file_snapshot(&file_id);
                        let local_path = Some(session.source_path.to_string_lossy().to_string());
                        state
                            .sessions
                            .lock()
                            .unwrap()
                            .insert(file_id.clone(), Arc::new(Mutex::new(session)));
                        opened_snapshots.push((snapshot, local_path));
                        results.push(ReadyItem {
                            path,
                            file_id,
                            ok: true,
                        });
                    }
                    Err(_) => results.push(ReadyItem {
                        path,
                        file_id,
                        ok: false,
                    }),
                }
            }
            let revision = if !opened_snapshots.is_empty() || workspace_opened {
                state.bump_workspace_revision()
            } else {
                state.workspace_revision()
            };
            if workspace_opened {
                if let Some(descriptor) = state.workspace_descriptor() {
                    let local_path = state
                        .current_workspace_dir()
                        .map(|dir| dir.to_string_lossy().to_string());
                    state.emit_rpc_event(loglayer_protocol::RpcEventKind::WorkspaceOpened {
                        workspace: descriptor,
                        local_path,
                    });
                }
            }
            for (snapshot, local_path) in opened_snapshots {
                state.emit_rpc_event(loglayer_protocol::RpcEventKind::FileLoaded {
                    file: snapshot,
                    local_path,
                });
            }
            let _ = reply.send(Ok((revision, RpcResult::Ready { results })));
        }
        RpcCommand::ConvertInvalidLog {
            path,
            encoding,
            policy_id,
            snapshot,
        } => {
            let resolved = match resolve_allowed_path(state, &path) {
                Ok(path) => path,
                Err(error) => {
                    let _ = reply.send(Err(error.with_request_id(&request_id)));
                    return;
                }
            };
            let source_path = resolved.to_string_lossy().to_string();
            let core_snapshot = snapshot_dto_to_core(&snapshot);
            match state.conversions.submit(
                None,
                source_path,
                core_snapshot,
                encoding,
                policy_id,
            ) {
                Ok(operation) => {
                    let revision = state.bump_workspace_revision();
                    let _ = reply.send(Ok((
                        revision,
                        RpcResult::ConversionStarted { operation },
                    )));
                }
                Err((code, message)) => {
                    let rpc_code = if code == "conversion_queue_full" {
                        RpcErrorCode::Unavailable
                    } else if code == "invalid_snapshot" {
                        RpcErrorCode::InvalidInput
                    } else {
                        RpcErrorCode::InvalidInput
                    };
                    let error = RpcError::new(rpc_code, message)
                        .with_request_id(&request_id)
                        .with_context("code", code);
                    let _ = reply.send(Err(error));
                }
            }
        }
        RpcCommand::CancelInvalidLogConversion { operation_id } => {
            match state.conversions.cancel(&operation_id) {
                Some(operation) => {
                    let revision = state.bump_workspace_revision();
                    let _ = reply.send(Ok((
                        revision,
                        RpcResult::ConversionOperation {
                            operation: Some(operation),
                        },
                    )));
                }
                None => {
                    let _ = reply.send(Err(RpcError::not_found(
                        "conversion operation not found",
                    )
                    .with_request_id(&request_id)
                    .with_context("operationId", &operation_id)));
                }
            }
        }
        RpcCommand::SetHiddenRunExpanded {
            file_id,
            run_start,
            expanded,
        } => {
            let Some(session_arc) = state.get_session(&file_id) else {
                let _ = reply.send(Err(RpcError::not_found("file is not open")
                    .with_request_id(&request_id)
                    .with_context("fileId", &file_id)));
                return;
            };
            let (changed, layout) = {
                let mut session = session_arc.lock().unwrap();
                if let Err(error) = ensure_source_baseline_for_read(&mut session, &file_id) {
                    let _ = reply.send(Err(error.with_request_id(&request_id)));
                    return;
                }
                match session.set_hidden_run_expanded(run_start, expanded) {
                    Ok(changed) => (changed, session.display_layout()),
                    Err(error) => {
                        let _ = reply.send(Err(map_core_error(error, &request_id)
                            .with_context("fileId", &file_id)
                            .with_context("runStart", run_start.to_string())));
                        return;
                    }
                }
            };
            let revision = if changed {
                state.bump_workspace_revision()
            } else {
                state.workspace_revision()
            };
            let _ = reply.send(Ok((revision, RpcResult::DisplayLayout { layout })));
        }
        RpcCommand::CollapseAllHiddenRuns { file_id } => {
            let Some(session_arc) = state.get_session(&file_id) else {
                let _ = reply.send(Err(RpcError::not_found("file is not open")
                    .with_request_id(&request_id)
                    .with_context("fileId", &file_id)));
                return;
            };
            let (changed, layout) = {
                let mut session = session_arc.lock().unwrap();
                if let Err(error) = ensure_source_baseline_for_read(&mut session, &file_id) {
                    let _ = reply.send(Err(error.with_request_id(&request_id)));
                    return;
                }
                let changed = session.collapse_all_hidden_runs();
                (changed, session.display_layout())
            };
            let revision = if changed {
                state.bump_workspace_revision()
            } else {
                state.workspace_revision()
            };
            let _ = reply.send(Ok((revision, RpcResult::DisplayLayout { layout })));
        }
        RpcCommand::RevealPhysicalLine {
            file_id,
            physical_index,
        } => {
            let Some(session_arc) = state.get_session(&file_id) else {
                let _ = reply.send(Err(RpcError::not_found("file is not open")
                    .with_request_id(&request_id)
                    .with_context("fileId", &file_id)));
                return;
            };
            let (display_index, changed, layout) = {
                let mut session = session_arc.lock().unwrap();
                if let Err(error) = ensure_source_baseline_for_read(&mut session, &file_id) {
                    let _ = reply.send(Err(error.with_request_id(&request_id)));
                    return;
                }
                match session.reveal_physical_line(physical_index) {
                    Some(outcome) => (
                        outcome.display_index as i64,
                        outcome.changed,
                        session.display_layout(),
                    ),
                    None => (-1, false, session.display_layout()),
                }
            };
            let revision = if changed {
                state.bump_workspace_revision()
            } else {
                state.workspace_revision()
            };
            let _ = reply.send(Ok((
                revision,
                RpcResult::RevealLine {
                    display_index,
                    layout,
                },
            )));
        }
        RpcCommand::CheckFileWatch { file_id } => {
            spawn_watch_job(state, host_tx, request_id, file_id, cancel, reply);
        }
        other => {
            let _ = reply.send(Err(RpcError::unavailable("command is not a mutation")
                .with_request_id(&request_id)
                .with_context("command", format!("{other:?}"))));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_plan_job(
    state: &Arc<AppState>,
    host_tx: &mpsc::Sender<HostMsg>,
    request_id: String,
    file_id: String,
    session_arc: Arc<Mutex<Session>>,
    layers: Vec<LayerSpec>,
    layers_json: String,
    search: Option<SearchConfig>,
    search_key: String,
    _search_dto: Option<SearchConfigDto>,
    cancel: CancelToken,
    reply: oneshot::Sender<HostResult>,
) {
    let operation = if search
        .as_ref()
        .map(|cfg| !cfg.query.is_empty())
        .unwrap_or(false)
    {
        "searching"
    } else {
        "filtering"
    };
    let emitter = ProgressEmitter::new(state.clone(), file_id.clone(), operation);

    let (job_seq, source, generation, summary_cache) = {
        let mut session = session_arc.lock().unwrap();
        // 计划/搜索与热读共用源基线栅栏：磁盘已替换/原地改写时不得基于旧行索引计算新视图，
        // 否则提交的计划会混合新旧字节；纯追加旧前缀一致仍可继续服务旧快照。
        if let Err(error) = ensure_source_baseline_for_read(&mut session, &file_id) {
            let _ = reply.send(Err(error.with_request_id(&request_id)));
            return;
        }
        session.job_seq += 1;
        let job_seq = session.job_seq;
        if let Some(previous) = session.active_cancel.replace(cancel.clone()) {
            previous.cancel();
        }
        (
            job_seq,
            session.source.clone(),
            session.generation,
            session.time_summaries.clone(),
        )
    };

    let cache_key = if layers_allow_cache(&layers) {
        Some(plan_cache_key(&source, &layers, &search_key))
    } else {
        None
    };
    let cached = cache_key
        .as_deref()
        .and_then(|key| state.plan_cache.lock().unwrap().get(key));
    if let Some(plan) = cached {
        emitter.emit_percent(100);
        let tx = host_tx.clone();
        tokio::spawn(async move {
            let _ = tx
                .send(HostMsg::CommitPlan {
                    file_id,
                    session_arc,
                    job_seq,
                    generation,
                    layers,
                    layers_json,
                    search,
                    plan,
                    cache_key,
                    computed_here: false,
                    duration_ms: 0,
                    cancel,
                    reply,
                })
                .await;
        });
        return;
    }

    let tx = host_tx.clone();
    let job_request_id = request_id.clone();
    let cancel_for_commit = cancel.clone();
    tokio::spawn(async move {
        let job_started = Instant::now();
        let source_for_job = source.clone();
        let layers_for_job = layers.clone();
        let search_for_job = search.clone();
        let cancel_for_job = cancel.clone();
        let summary_cache_for_job = summary_cache.clone();
        let emitter_for_job = emitter.clone();
        let computed = tokio::task::spawn_blocking(move || {
            let needed_formats = required_time_summary_formats(&layers_for_job);
            let total_formats = needed_formats.len().max(1) as f32;
            let mut summaries: TimeSummaryMap = BTreeMap::new();
            for (index, format) in needed_formats.into_iter().enumerate() {
                let existing = summary_cache_for_job
                    .lock()
                    .unwrap()
                    .get(format)
                    .filter(|entry| entry.generation == source_for_job.generation)
                    .map(|entry| entry.blocks.clone());
                let blocks = match existing {
                    Some(blocks) => blocks,
                    None => {
                        let base_fraction = (index as f32 / total_formats) * 0.35;
                        let span = 0.35 / total_formats;
                        let progress_emitter = emitter_for_job.clone();
                        let callback = move |fraction: f32| {
                            progress_emitter
                                .emit_fraction(base_fraction + fraction.clamp(0.0, 1.0) * span);
                        };
                        let built = Arc::new(build_chunk_time_summaries_with_progress(
                            &source_for_job,
                            format,
                            Some(&cancel_for_job),
                            Some(&callback),
                        )?);
                        #[cfg(test)]
                        wait_test_summary_build_gate();
                        let mut cache = summary_cache_for_job.lock().unwrap();
                        if cache
                            .get(format)
                            .map(|entry| entry.generation <= source_for_job.generation)
                            .unwrap_or(true)
                        {
                            cache.insert(
                                format.to_string(),
                                CachedTimeSummary {
                                    generation: source_for_job.generation,
                                    blocks: built.clone(),
                                },
                            );
                        }
                        drop(cache);
                        built
                    }
                };
                summaries.insert(format.to_string(), blocks);
            }
            emitter_for_job.emit_fraction(0.35);
            let plan_emitter = emitter_for_job.clone();
            let callback = move |fraction: f32| {
                plan_emitter.emit_fraction(0.35 + fraction.clamp(0.0, 1.0) * 0.65);
            };
            let summary_ref = if summaries.is_empty() {
                None
            } else {
                Some(&summaries)
            };
            let plan = compute_plan_with_summaries_and_progress(
                &source_for_job,
                &layers_for_job,
                search_for_job.as_ref(),
                Some(&cancel_for_job),
                summary_ref,
                Some(&callback),
            )?;
            emitter_for_job.emit_fraction(1.0);
            Ok::<_, CoreError>(plan)
        })
        .await;
        match computed {
            Ok(Ok(plan)) => {
                let duration_ms = job_started.elapsed().as_millis() as u64;
                let _ = tx
                    .send(HostMsg::CommitPlan {
                        file_id,
                        session_arc,
                        job_seq,
                        generation,
                        layers,
                        layers_json,
                        search,
                        plan: Arc::new(plan),
                        cache_key,
                        computed_here: true,
                        duration_ms,
                        cancel: cancel_for_commit.clone(),
                        reply,
                    })
                    .await;
            }
            Ok(Err(error)) => {
                release_active_cancel_if_current(&session_arc, job_seq);
                let _ = reply
                    .send(Err(map_core_error(error, &job_request_id)
                        .with_context("fileId", &file_id)));
            }
            Err(error) => {
                release_active_cancel_if_current(&session_arc, job_seq);
                let _ = reply.send(Err(RpcError::internal(format!(
                    "plan job failed: {error}"
                ))
                .with_request_id(&job_request_id)));
            }
        }
    });
}

fn restore_watch_ready_after_failure(
    state: &AppState,
    file_id: &str,
    snapshot: &watch::WatchSnapshot,
    watch_job_seq: u64,
) {
    let Some(arc) = state.get_session(file_id) else {
        return;
    };
    let status = {
        let mut session = arc.lock().unwrap();
        if session.instance_id != snapshot.instance_id
            || session.generation != snapshot.generation
            || session.watch_job_seq != watch_job_seq
            || session.watch_state != WatchState::Updating
        {
            None
        } else {
            session.watch_state = WatchState::Ready;
            session.watch_cancel = None;
            session.revision += 1;
            session.sequence += 1;
            Some(session.watch_status(file_id))
        }
    };
    if let Some(status) = status {
        state.emit_rpc_event(loglayer_protocol::RpcEventKind::FileWatchUpdated { status });
    }
}

/// 失败/取消/过期栅栏拒绝的编码任务若仍属当前会话请求，清理 active_cancel，
/// 并恢复被其抢占且无监视任务持有的 updating 孤儿状态。
fn settle_aborted_encoding_job(
    state: &AppState,
    file_id: &str,
    session_arc: &Arc<Mutex<Session>>,
    job_seq: u64,
) {
    let status = {
        let mut session = session_arc.lock().unwrap();
        if session.job_seq != job_seq {
            return;
        }
        session.active_cancel = None;
        if session.watch_state == WatchState::Updating && session.watch_cancel.is_none() {
            session.watch_state = WatchState::Ready;
            session.revision += 1;
            session.sequence += 1;
            Some(session.watch_status(file_id))
        } else {
            None
        }
    };
    if let Some(status) = status {
        state.emit_rpc_event(loglayer_protocol::RpcEventKind::FileWatchUpdated { status });
    }
}

/// 计划/搜索/过滤任务失败、取消或栅栏过期时释放仍属于当前请求的 active_cancel，
/// 避免误清后续新任务的取消令牌。
fn release_active_cancel_if_current(session_arc: &Arc<Mutex<Session>>, job_seq: u64) {
    if let Ok(mut session) = session_arc.lock() {
        if session.job_seq == job_seq {
            session.active_cancel = None;
        }
    }
}

fn spawn_watch_job(
    state: &Arc<AppState>,
    host_tx: &mpsc::Sender<HostMsg>,
    request_id: String,
    file_id: String,
    cancel: CancelToken,
    reply: oneshot::Sender<HostResult>,
) {
    let Some(session_arc) = state.get_session(&file_id) else {
        let _ = reply.send(Err(RpcError::not_found("file is not open")
            .with_request_id(&request_id)
            .with_context("fileId", &file_id)));
        return;
    };
    let (snapshot, compressed) = {
        let session = session_arc.lock().unwrap();
        (watch::take_snapshot(&session), session.compressed)
    };
    if compressed {
        let status = {
            let session = session_arc.lock().unwrap();
            session.watch_status(&file_id)
        };
        let revision = state.workspace_revision();
        let _ = reply.send(Ok((revision, RpcResult::FileWatch { status: status.clone() })));
        return;
    }
    let state_for_job = state.clone();
    let tx = host_tx.clone();
    let job_request_id = request_id.clone();
    tokio::spawn(async move {
        let meta = match watch::read_meta(&snapshot.source_path) {
            Ok(meta) => meta,
            Err(_) => {
                let (status, changed) = match state_for_job.get_session(&file_id) {
                    Some(arc) => {
                        let mut session = arc.lock().unwrap();
                        let same_source = session.instance_id == snapshot.instance_id
                            && session.generation == snapshot.generation
                            && session.last_size == snapshot.last_size
                            && session.last_mtime_ns == snapshot.last_mtime_ns
                            && session.last_ctime_ns == snapshot.last_ctime_ns;
                        let mut changed = false;
                        if same_source
                            && (session.watch_state != WatchState::Unavailable
                                || session.watch_cancel.is_some())
                        {
                            if session.watch_state != WatchState::Unavailable {
                                session.watch_state = WatchState::Unavailable;
                                session.revision += 1;
                                session.sequence += 1;
                                changed = true;
                            }
                            // 不可访问状态必须使在途监视刷新失效，避免迟到结果覆盖为 ready。
                            session.watch_job_seq += 1;
                            if let Some(previous) = session.watch_cancel.take() {
                                previous.cancel();
                            }
                        }
                        let status = if same_source {
                            session.watch_status_with_state(&file_id, WatchState::Unavailable)
                        } else {
                            session.watch_status(&file_id)
                        };
                        (status, changed)
                    }
                    None => (unavailable_watch_status(&file_id, &snapshot), false),
                };
                let revision = state_for_job.workspace_revision();
                // 仅在监视状态实际变化时广播，避免重复轮询产生同状态冗余事件。
                if changed {
                    state_for_job.emit_rpc_event(loglayer_protocol::RpcEventKind::FileWatchUpdated {
                        status: status.clone(),
                    });
                }
                let _ = reply.send(Ok((
                    revision,
                    RpcResult::FileWatch {
                        status,
                    },
                )));
                return;
            }
        };
        let core_meta_same = meta.size == snapshot.last_size
            && meta.mtime_ns == snapshot.last_mtime_ns
            && meta.dev == snapshot.file_dev
            && meta.ino == snapshot.file_ino;
        let ctime_same = meta.ctime_ns == snapshot.last_ctime_ns;
        // 文件从 unavailable 恢复时（例如原样移回），rename 会更新 ctime；
        // 仅在内容指纹仍与快照一致时允许快速恢复并同步新 ctime 基线（避免 rename 改 ctime
        // 触发无谓重建）；同大小同 mtime 但内容已被改写时必须走刷新流程重建源与计划。
        let recovering_unavailable = !ctime_same
            && state_for_job
                .get_session(&file_id)
                .map(|arc| arc.lock().unwrap().watch_state == WatchState::Unavailable)
                .unwrap_or(false);
        let unchanged_content = if recovering_unavailable {
            loglayer_core::source::file_content_fingerprint(&snapshot.source_path)
                .map(|fingerprint| fingerprint == snapshot.source.content_fingerprint())
                .unwrap_or(false)
        } else {
            ctime_same
        };
        if core_meta_same && unchanged_content {
            let (status, changed) = state_for_job
                .get_session(&file_id)
                .map(|arc| {
                    let mut session = arc.lock().unwrap();
                    let mut changed = false;
                    if session.instance_id == snapshot.instance_id
                        && session.generation == snapshot.generation
                        && session.last_size == snapshot.last_size
                        && session.last_mtime_ns == snapshot.last_mtime_ns
                        && session.last_ctime_ns == snapshot.last_ctime_ns
                        && session.file_dev == snapshot.file_dev
                        && session.file_ino == snapshot.file_ino
                        && session.watch_state != WatchState::Ready
                    {
                        session.watch_state = WatchState::Ready;
                        // 快速路径已有权威结果，失效仍在途的旧监视刷新避免重复提交。
                        session.watch_job_seq += 1;
                        if let Some(previous) = session.watch_cancel.take() {
                            previous.cancel();
                        }
                        session.last_ctime_ns = meta.ctime_ns;
                        session.verified_append_meta = None;
                        session.revision += 1;
                        session.sequence += 1;
                        changed = true;
                    }
                    (session.watch_status(&file_id), changed)
                })
                .unwrap_or_else(|| (unavailable_watch_status(&file_id, &snapshot), false));
            let revision = state_for_job.workspace_revision();
            // 元数据未变的快速路径恢复（unavailable -> ready）同样是状态变化，必须通知订阅者。
            if changed {
                state_for_job.emit_rpc_event(loglayer_protocol::RpcEventKind::FileWatchUpdated {
                    status: status.clone(),
                });
            }
            let _ = reply.send(Ok((
                revision,
                RpcResult::FileWatch {
                    status: status.clone(),
                },
            )));
            return;
        }
        let new_generation = state_for_job.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let (watch_job_seq, watch_cancel, updating_status) = {
            let mut session = session_arc.lock().unwrap();
            if session.instance_id != snapshot.instance_id
                || session.generation != snapshot.generation
                || session.last_size != snapshot.last_size
                || session.last_mtime_ns != snapshot.last_mtime_ns
                || session.last_ctime_ns != snapshot.last_ctime_ns
            {
                let status = session.watch_status(&file_id);
                drop(session);
                let _ = reply.send(Ok((
                    state_for_job.workspace_revision(),
                    RpcResult::FileWatch { status },
                )));
                return;
            }
            session.watch_job_seq += 1;
            let seq = session.watch_job_seq;
            if let Some(previous) = session.watch_cancel.replace(cancel.clone()) {
                previous.cancel();
            }
            let updating = if session.watch_state != WatchState::Updating {
                session.watch_state = WatchState::Updating;
                session.revision += 1;
                session.sequence += 1;
                Some(session.watch_status(&file_id))
            } else {
                None
            };
            (seq, cancel.clone(), updating)
        };
        if let Some(status) = updating_status {
            state_for_job.emit_rpc_event(loglayer_protocol::RpcEventKind::FileWatchUpdated {
                status,
            });
        }
        let cancel_for_job = watch_cancel.clone();
        let snapshot_for_job = snapshot.clone();
        let computed = tokio::task::spawn_blocking(move || {
            watch::compute_refresh(&snapshot_for_job, meta, new_generation, &cancel_for_job)
        })
        .await;
        match computed {
            Ok(Ok(refresh)) => {
                let _ = tx
                    .send(HostMsg::CommitWatch {
                        file_id,
                        session_arc,
                        snapshot,
                        refresh,
                        meta,
                        watch_job_seq,
                        reply,
                    })
                    .await;
            }
            Ok(Err(error)) => {
                restore_watch_ready_after_failure(
                    &state_for_job,
                    &file_id,
                    &snapshot,
                    watch_job_seq,
                );
                let _ = reply.send(Err(map_core_error(error, &job_request_id)
                    .with_context("fileId", &file_id)));
            }
            Err(error) => {
                restore_watch_ready_after_failure(
                    &state_for_job,
                    &file_id,
                    &snapshot,
                    watch_job_seq,
                );
                let _ = reply.send(Err(RpcError::internal(format!(
                    "watch job failed: {error}"
                ))
                .with_request_id(&job_request_id)));
            }
        }
    });
}

fn unavailable_watch_status(
    file_id: &str,
    snapshot: &watch::WatchSnapshot,
) -> loglayer_protocol::FileWatchStatus {
    loglayer_protocol::FileWatchStatus {
        file_id: file_id.to_string(),
        session_id: snapshot.instance_id.clone(),
        revision: 0,
        sequence: 0,
        generation: 0,
        appended_total: 0,
        state: WatchState::Unavailable,
        change: "unavailable".into(),
        raw_line_count: snapshot.source.line_count(),
        line_count: 0,
        match_count: 0,
        display_layout: DisplayLayout {
            display_len: 0,
            hidden_run_count: 0,
            expanded_run_count: 0,
            layout_revision: 0,
            search_match_count: 0,
        },
        size: snapshot.last_size,
    }
}

async fn execute_read(state: &Arc<AppState>, command: RpcCommand) -> Result<RpcResult, RpcError> {
    match command {
        RpcCommand::Ping => Ok(RpcResult::Pong {
            version: env!("CARGO_PKG_VERSION").to_string(),
            protocol_version: RPC_PROTOCOL_VERSION,
        }),
        RpcCommand::ListOpenFiles => {
            let mut file_ids: Vec<String> = state.sessions.lock().unwrap().keys().cloned().collect();
            file_ids.sort();
            Ok(RpcResult::OpenFiles { file_ids })
        }
        RpcCommand::GetFileInfo { file_id } => match state.file_snapshot_checked(&file_id)? {
            Some(file) => Ok(RpcResult::FileInfo { file }),
            None => Err(
                RpcError::not_found("file is not open").with_context("fileId", &file_id)
            ),
        },
        RpcCommand::ListDirectory { path } => {
            let resolved = resolve_allowed_path(state, &path)?;
            let entries: Vec<DirectoryEntry> =
                crate::list_directory_items(&resolved.to_string_lossy())
                    .into_iter()
                    .filter_map(|value| serde_json::from_value::<DirectoryEntry>(value).ok())
                    .collect();
            Ok(RpcResult::DirectoryEntries { entries })
        }
        RpcCommand::ListLogsInFolder { path } => {
            let resolved = resolve_allowed_path(state, &path)?;
            let mut items = Vec::new();
            crate::collect_log_files(&resolved, &mut items);
            let files: Vec<FolderLogFile> = items
                .into_iter()
                .filter_map(|value| serde_json::from_value::<FolderLogFile>(value).ok())
                .collect();
            Ok(RpcResult::FolderFiles { files })
        }
        RpcCommand::SelectFiles => Ok(RpcResult::SelectedFiles { paths: Vec::new() }),
        RpcCommand::SelectFolder => Ok(RpcResult::FolderSelection {
            path: String::new(),
        }),
        RpcCommand::HasNativeDialogs => Ok(RpcResult::Platform {
            platform: crate::get_platform_name(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            native_dialogs: false,
        }),
        RpcCommand::GetPlatform => Ok(RpcResult::Platform {
            platform: crate::get_platform_name(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            native_dialogs: false,
        }),
        RpcCommand::GetEncodings => {
            let encodings = loglayer_core::encoding::list_encoding_options()
                .into_iter()
                .filter_map(|value| serde_json::from_value::<EncodingOption>(value).ok())
                .collect();
            Ok(RpcResult::EncodingOptions { encodings })
        }
        RpcCommand::InspectTextFile { path, encoding } => {
            let resolved = resolve_allowed_path(state, &path)?;
            let joined = tokio::task::spawn_blocking(move || {
                text_validation::inspect_log_file(&resolved, encoding.as_deref(), None)
            })
            .await
            .map_err(|error| RpcError::internal(format!("inspect job failed: {error}")))?;
            match joined {
                Ok(inspection) => Ok(RpcResult::TextInspection {
                    inspection: inspection_to_dto(&inspection),
                }),
                Err(error) => Err(map_validation_error(error, "")),
            }
        }
        RpcCommand::GetInvalidLogConversion { operation_id } => state
            .conversions
            .get(&operation_id)
            .map(|operation| RpcResult::ConversionOperation {
                operation: Some(operation),
            })
            .ok_or_else(|| {
                RpcError::not_found("conversion operation not found")
                    .with_context("operationId", &operation_id)
            }),
        RpcCommand::ReadVisibleLines {
            file_id,
            start_line,
            count,
            session_id,
            revision,
        } => {
            let Some(session_arc) = state.get_session(&file_id) else {
                return Err(RpcError::not_found("file is not open").with_context("fileId", &file_id));
            };
            let mut session = session_arc.lock().unwrap();
            if let Some(sid) = session_id.as_deref() {
                if !sid.is_empty() && sid != session.instance_id {
                    return Err(RpcError::stale("stale file view")
                        .with_context("fileId", &file_id)
                        .with_context("sessionId", sid));
                }
            }
            if let Some(rev) = revision {
                if rev != session.revision {
                    return Err(RpcError::stale("stale file view")
                        .with_context("fileId", &file_id)
                        .with_context("expectedRevision", rev.to_string())
                        .with_context("currentRevision", session.revision.to_string()));
                }
            }
            ensure_source_baseline_for_read(&mut session, &file_id)?;
            let render_started = Instant::now();
            let bounded_count = usize::try_from(count)
                .unwrap_or(usize::MAX)
                .min(MAX_VISIBLE_LINE_WINDOW);
            let raw = session.read_visible_lines(start_line, bounded_count);
            let rows = raw
                .into_iter()
                .map(|value| {
                    if value.is_null() {
                        None
                    } else {
                        serde_json::from_value::<LineRow>(value).ok()
                    }
                })
                .collect();
            state.record_stage_timing("render", Some(&file_id), render_started.elapsed());
            Ok(RpcResult::VisibleLines {
                lines: VisibleLines {
                    rows,
                    session_id: session.instance_id.clone(),
                    revision: session.revision,
                },
            })
        }
        RpcCommand::ReadDisplayRows {
            file_id,
            start_row,
            count,
            session_id,
            revision,
            layout_revision,
        } => {
            let Some(session_arc) = state.get_session(&file_id) else {
                return Err(RpcError::not_found("file is not open").with_context("fileId", &file_id));
            };
            let mut session = session_arc.lock().unwrap();
            if let Some(sid) = session_id.as_deref() {
                if !sid.is_empty() && sid != session.instance_id {
                    return Err(RpcError::stale("stale file view")
                        .with_context("fileId", &file_id)
                        .with_context("sessionId", sid));
                }
            }
            if let Some(rev) = revision {
                if rev != session.revision {
                    return Err(RpcError::stale("stale file view")
                        .with_context("fileId", &file_id)
                        .with_context("expectedRevision", rev.to_string())
                        .with_context("currentRevision", session.revision.to_string()));
                }
            }
            let layout = session.display_layout();
            if let Some(expected_layout) = layout_revision {
                if expected_layout != layout.layout_revision {
                    return Err(RpcError::stale("stale display layout")
                        .with_context("fileId", &file_id)
                        .with_context("expectedLayoutRevision", expected_layout.to_string())
                        .with_context("currentLayoutRevision", layout.layout_revision.to_string()));
                }
            }
            ensure_source_baseline_for_read(&mut session, &file_id)?;
            let render_started = Instant::now();
            let bounded_count = (count.max(0) as usize).min(MAX_VISIBLE_LINE_WINDOW);
            let rows = session.read_display_rows(start_row, bounded_count);
            state.record_stage_timing("render", Some(&file_id), render_started.elapsed());
            Ok(RpcResult::DisplayRows {
                lines: DisplayRows {
                    rows,
                    session_id: session.instance_id.clone(),
                    revision: session.revision,
                    layout,
                },
            })
        }
        RpcCommand::GetLinesByIndices { file_id, indices } => {
            let Some(session_arc) = state.get_session(&file_id) else {
                return Err(RpcError::not_found("file is not open").with_context("fileId", &file_id));
            };
            let mut session = session_arc.lock().unwrap();
            ensure_source_baseline_for_read(&mut session, &file_id)?;
            let rows = session
                .read_lines_by_indices(&indices)
                .into_iter()
                .filter_map(|value| serde_json::from_value::<LineByIndex>(value).ok())
                .collect();
            Ok(RpcResult::LinesByIndices { rows })
        }
        RpcCommand::GetSearchMatchIndex { file_id, rank } => {
            let index = match state.get_session(&file_id) {
                Some(arc) => {
                    let mut session = arc.lock().unwrap();
                    ensure_source_baseline_for_read(&mut session, &file_id)?;
                    session.search_match_rank_to_visual(rank)
                }
                None => -1,
            };
            Ok(RpcResult::SearchMatchIndex { visual_index: index })
        }
        RpcCommand::GetSearchMatchPhysical { file_id, rank } => {
            let physical_index = match state.get_session(&file_id) {
                Some(arc) => {
                    let mut session = arc.lock().unwrap();
                    ensure_source_baseline_for_read(&mut session, &file_id)?;
                    session.search_match_rank_to_physical(rank)
                }
                None => -1,
            };
            Ok(RpcResult::SearchMatchPhysical { physical_index })
        }
        RpcCommand::GetNearestSearchRank {
            file_id,
            current_index,
            direction,
        } => {
            let rank = match state.get_session(&file_id) {
                Some(arc) => {
                    let mut session = arc.lock().unwrap();
                    ensure_source_baseline_for_read(&mut session, &file_id)?;
                    session.nearest_search_rank(current_index, direction_str(direction))
                }
                None => -1,
            };
            Ok(RpcResult::SearchRank { rank })
        }
        RpcCommand::GetNearestSearchRankAtPhysical {
            file_id,
            physical_index,
            direction,
        } => {
            let rank = match state.get_session(&file_id) {
                Some(arc) => {
                    let mut session = arc.lock().unwrap();
                    ensure_source_baseline_for_read(&mut session, &file_id)?;
                    session.nearest_search_rank_at_physical(physical_index, direction_str(direction))
                }
                None => -1,
            };
            Ok(RpcResult::SearchRank { rank })
        }
        RpcCommand::GetSearchMatchesRange {
            file_id,
            start_rank,
            count,
        } => {
            let ranks = match state.get_session(&file_id) {
                Some(arc) => {
                    let mut session = arc.lock().unwrap();
                    ensure_source_baseline_for_read(&mut session, &file_id)?;
                    let matches = session.effective_matches();
                    // 先校验起点是否存在，再从位图按 rank 直接 select，避免 `.iter().skip(huge)`
                    // 在持锁期间线性扫过全部匹配造成超长退化；越界起点 O(1) 返回空。
                    if start_rank >= matches.count() {
                        Vec::new()
                    } else {
                        let take = count.min(MAX_SEARCH_MATCHES_RANGE as u64);
                        let mut ranks = Vec::with_capacity(
                            take.min(matches.count().saturating_sub(start_rank)) as usize,
                        );
                        for offset in 0..take {
                            let Some(rank) = start_rank.checked_add(offset) else {
                                break;
                            };
                            let Some(line) = matches.select(rank) else {
                                break;
                            };
                            ranks.push(line);
                        }
                        ranks
                    }
                }
                None => Vec::new(),
            };
            Ok(RpcResult::SearchRanks { ranks })
        }
        RpcCommand::GetSearchResultsPage {
            file_id,
            start_rank,
            count,
        } => {
            let Some(arc) = state.get_session(&file_id) else {
                return Ok(RpcResult::SearchPage { rows: Vec::new() });
            };
            let mut session = arc.lock().unwrap();
            ensure_source_baseline_for_read(&mut session, &file_id)?;
            let rows = session
                .search_results_page(start_rank, count)
                .into_iter()
                .filter_map(|value| serde_json::from_value::<SearchPageRow>(value).ok())
                .collect();
            Ok(RpcResult::SearchPage { rows })
        }
        RpcCommand::PhysicalToVisualIndex {
            file_id,
            physical_index,
        } => {
            let visual_index = match state.get_session(&file_id) {
                Some(arc) => {
                    let mut session = arc.lock().unwrap();
                    ensure_source_baseline_for_read(&mut session, &file_id)?;
                    session.physical_to_visual(physical_index)
                }
                None => physical_index,
            };
            Ok(RpcResult::VisualIndex { visual_index })
        }

        RpcCommand::VisualToPhysicalIndex {
            file_id,
            visual_index,
        } => {
            let physical_index = match state.get_session(&file_id) {
                Some(arc) => {
                    let mut session = arc.lock().unwrap();
                    ensure_source_baseline_for_read(&mut session, &file_id)?;
                    session.visual_to_physical(visual_index)
                }
                None => -1,
            };
            Ok(RpcResult::PhysicalIndex { physical_index })
        }
        RpcCommand::GetBookmarks { file_id } => {
            let bookmarks = match state.get_session(&file_id) {
                Some(arc) => {
                    let mut session = arc.lock().unwrap();
                    ensure_source_baseline_for_read(&mut session, &file_id)?;
                    session.bookmarks_dto()
                }
                None => Vec::new(),
            };
            Ok(RpcResult::Bookmarks { bookmarks })
        }
        RpcCommand::GetNearestBookmarkIndex {
            file_id,
            current_index,
            direction,
        } => {
            let visual_index = match state.get_session(&file_id) {
                Some(arc) => {
                    let mut session = arc.lock().unwrap();
                    ensure_source_baseline_for_read(&mut session, &file_id)?;
                    session.bookmark_nearest_visual(current_index, direction_str(direction))
                }
                None => -1,
            };
            Ok(RpcResult::NearestBookmarkIndex { visual_index })
        }
        RpcCommand::GetNearestBookmarkPhysical {
            file_id,
            physical_index,
            direction,
        } => {
            let physical_index = match state.get_session(&file_id) {
                Some(arc) => {
                    let mut session = arc.lock().unwrap();
                    ensure_source_baseline_for_read(&mut session, &file_id)?;
                    session.nearest_bookmark_physical(physical_index, direction_str(direction))
                }
                None => -1,
            };
            Ok(RpcResult::NearestBookmarkPhysical { physical_index })
        }
        RpcCommand::GetLogLevelStats { file_id } => {
            let Some(session_arc) = state.get_session(&file_id) else {
                return Err(RpcError::not_found("file is not open").with_context("fileId", &file_id));
            };
            // 同一会话并发统计请求单飞去重：仅一个扫描执行，其余等待后命中缓存；
            // 重算在会话锁外（阻塞线程池）执行，避免整文件扫描阻塞可见行读取。
            let flight = session_arc.lock().unwrap().level_stats_lock.clone();
            let _flight_guard = flight.lock().await;
            loop {
                let (source, source_key) = {
                    let mut session = session_arc.lock().unwrap();
                    ensure_source_baseline_for_read(&mut session, &file_id)?;
                    let source_key = (session.source.generation, session.source.size);
                    if let Some((cached_key, stats)) = &session.level_stats_cache {
                        if *cached_key == source_key {
                            state.record_cache_source("level_stats", true);
                            return Ok(RpcResult::LogLevelStats {
                                stats: stats.clone(),
                            });
                        }
                    }
                    (session.source.clone(), source_key)
                };
                let stats = tokio::task::spawn_blocking(move || {
                    loglayer_core::layers::count_log_levels(&source)
                })
                .await
                .map_err(|error| {
                    RpcError::internal(format!("level stats job failed: {error}"))
                })?;
                state.record_cache_source("level_stats", false);
                let mut session = session_arc.lock().unwrap();
                if (session.source.generation, session.source.size) == source_key {
                    ensure_source_baseline_for_read(&mut session, &file_id)?;
                    session.level_stats_cache = Some((source_key, stats.clone()));
                    return Ok(RpcResult::LogLevelStats { stats });
                }
                // 扫描期间源版本变化：保持单飞锁，针对新版本重新计算。
            }
        }
        RpcCommand::GetWorkspaceState { key, folder_path } => {
            let resolved_folder = resolve_allowed_folder(state, folder_path.as_deref())?;
            let raw = state.get_workspace_state(&key, resolved_folder.as_deref());
            let value = if raw.is_empty() { None } else { Some(raw) };
            Ok(RpcResult::WorkspaceValue { value })
        }
        RpcCommand::GetWorkspaceFiles { folder_path } => {
            let resolved_folder = resolve_allowed_folder(state, folder_path.as_deref())?;
            let files = state.get_workspace_files(resolved_folder.as_deref());
            Ok(RpcResult::WorkspaceFiles { files })
        }
        RpcCommand::LoadWorkspaceConfig { folder_path } => {
            let resolved_folder = resolve_allowed_path(state, &folder_path)?
                .to_string_lossy()
                .to_string();
            let raw = state.load_workspace_config(&resolved_folder);
            let config = parse_workspace_config(&raw);
            Ok(RpcResult::WorkspaceConfig { config })
        }
        RpcCommand::GetCacheConfig => {
            let mb = *state.cache_size_mb.lock().unwrap();
            let file_count = state.sessions.lock().unwrap().len();
            let stats: CacheStats = state.plan_cache.lock().unwrap().stats();
            Ok(RpcResult::CacheConfig {
                config: CacheConfigDto {
                    cache_size_mb: mb,
                    total_bytes: stats.used_bytes,
                    file_count,
                    entries: stats.entries,
                    hits: stats.hits,
                    misses: stats.misses,
                    evictions: stats.evictions,
                },
            })
        }
        RpcCommand::GetWorkerConfig => Ok(RpcResult::WorkerConfig {
            config: WorkerConfigDto {
                max_workers: *state.max_workers.lock().unwrap(),
                cpu_count: std::thread::available_parallelism()
                    .map(|n| n.get())
                    .unwrap_or(4),
            },
        }),
        RpcCommand::ExportVisibleContent {
            file_id,
            format,
            include_line_numbers,
        } => export_visible(state, &file_id, format, include_line_numbers),
        RpcCommand::ExportLogs {
            file_id,
            output_path,
            format,
            include_line_numbers,
        } => export_logs(state, &file_id, &output_path, format, include_line_numbers),
        RpcCommand::SearchWorkspace {
            root,
            query,
            regex,
            case_sensitive,
            whole_word,
            max_results,
        } => {
            let resolved_root = resolve_allowed_path(state, &root)?
                .to_string_lossy()
                .to_string();
            let result = search_workspace_impl(
                resolved_root,
                query,
                regex,
                case_sensitive,
                whole_word,
                max_results,
            )
            .await?;
            Ok(RpcResult::WorkspaceSearch { result })
        }
        RpcCommand::GetLayerRegistry => {
            let entries = crate::state::build_registry()
                .as_array()
                .cloned()
                .unwrap_or_default();
            Ok(RpcResult::Registry { entries })
        }
        RpcCommand::GetUiWidgets => {
            let widgets = crate::state::build_widgets()
                .as_array()
                .cloned()
                .unwrap_or_default();
            Ok(RpcResult::Widgets { widgets })
        }
        RpcCommand::GetWidgetData { type_id } => {
            let data = if type_id == "demo.basics:system-stats" {
                json!({
                    "text": "CPU: 12% | MEM: 42%",
                    "color": "rgb(59, 130, 246)",
                    "tooltip": "System resources usage\nCPU: 12%\nMemory: 42%",
                })
            } else {
                json!({})
            };
            Ok(RpcResult::WidgetData { data })
        }
        RpcCommand::ReloadPlugins => Ok(RpcResult::Ack { ok: true }),
        RpcCommand::GetDiagnostics => Ok(RpcResult::Diagnostics {
            report: build_diagnostics(state),
        }),
        RpcCommand::GetSnapshot => {
            let snapshot = state.workspace_snapshot();
            Ok(RpcResult::Snapshot { snapshot })
        }
        other => Err(RpcError::unavailable("command not supported in read path")
            .with_context("command", format!("{other:?}"))),
    }
}

fn build_diagnostics(state: &AppState) -> DiagnosticsReport {
    // 诊断快照只读已提交状态：各集合短暂加锁后复制，避免与并发打开/关闭/提交互相阻塞或看到中间态。
    let stats = state.plan_cache.lock().unwrap().stats();
    let cache_stats = state.cache_sources_snapshot();
    let stage_timings = state.stage_timings_snapshot();
    let session_arcs: Vec<(String, Arc<Mutex<Session>>)> = {
        let sessions = state.sessions.lock().unwrap();
        let mut entries: Vec<_> = sessions
            .iter()
            .map(|(file_id, session)| (file_id.clone(), session.clone()))
            .collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        entries
    };
    let mut sessions = Vec::with_capacity(session_arcs.len());
    for (file_id, arc) in session_arcs {
        let Ok(session) = arc.lock() else {
            continue;
        };
        sessions.push(SessionDiagnostic {
            file_id,
            source_id: session.source_id(),
            source_version: session.source_version(),
            session_id: session.instance_id.clone(),
            revision: session.revision,
            sequence: session.sequence,
            visible_len: session.visible_len(),
            match_count: session.match_len() as u64,
            display_layout: session.display_layout(),
            encoding: session.source.encoding.clone(),
            size: session.source.size,
            watch_state: if session.compressed {
                WatchState::Unavailable
            } else {
                session.watch_state
            },
        });
    }
    DiagnosticsReport {
        workspace_revision: state.workspace_revision(),
        event_sequence: state.event_sequence(),
        cache_stats,
        cache_entries: stats.entries,
        cache_used_bytes: stats.used_bytes,
        cache_capacity_bytes: stats.capacity_bytes,
        cache_evictions: stats.evictions,
        sessions,
        stage_timings,
    }
}

fn map_export_error(error: ExportError) -> RpcError {
    match error {
        ExportError::SourceUnavailable => RpcError::unavailable(FILE_VIEW_UNAVAILABLE),
        ExportError::Io(error) => RpcError::internal(format!("export failed: {error}")),
    }
}

fn export_visible(
    state: &AppState,
    file_id: &str,
    format: ProtoExportFormat,
    include_line_numbers: bool,
) -> Result<RpcResult, RpcError> {
    let Some(session_arc) = state.get_session(file_id) else {
        return Err(RpcError::not_found("file is not open").with_context("fileId", file_id));
    };
    let snapshot = {
        let session = session_arc.lock().unwrap();
        if session.visible_len() == 0 {
            return Err(RpcError::invalid_input("no visible lines to export"));
        }
        session.export_snapshot().map_err(map_export_error)?
    };
    let core_format = match format {
        ProtoExportFormat::Txt => CoreExportFormat::Txt,
        ProtoExportFormat::Json => CoreExportFormat::Json,
        ProtoExportFormat::Csv => CoreExportFormat::Csv,
    };
    let export_started = Instant::now();
    let mut buffer: Vec<u8> = Vec::new();
    let source_file = snapshot.source_stem();
    let options = ExportOptions {
        format: core_format,
        include_line_numbers,
        source_file: &source_file,
    };
    let result = match snapshot.write_export(&mut buffer, Some(MAX_EXPORT_LINES), &options) {
        Ok(summary) => {
            let content = String::from_utf8_lossy(&buffer).into_owned();
            let stem = if source_file.is_empty() {
                "export".to_string()
            } else {
                source_file
            };
            Ok(RpcResult::ExportContent {
                export: ExportContentDto {
                    content,
                    filename: format!("{stem}_filtered.{}", format.as_str()),
                    truncated: summary.truncated,
                    line_count: summary.lines_written,
                    format,
                },
            })
        }
        Err(error) => Err(map_export_error(error)),
    };
    state.record_stage_timing("export", Some(file_id), export_started.elapsed());
    result
}

fn export_logs(
    state: &AppState,
    file_id: &str,
    output_path: &str,
    format: ProtoExportFormat,
    include_line_numbers: bool,
) -> Result<RpcResult, RpcError> {
    use std::io::Write;
    let resolved_path = resolve_allowed_path(state, output_path)?;
    let Some(session_arc) = state.get_session(file_id) else {
        return Err(RpcError::not_found("file is not open").with_context("fileId", file_id));
    };
    let snapshot = session_arc
        .lock()
        .unwrap()
        .export_snapshot()
        .map_err(map_export_error)?;
    // 写目标若指向任一已打开会话的源文件（含当前会话快照、其他会话及 gzip 解压派生源，
    // 含相对段/符号链接/硬链接别名），File::create 会截断源文件并使只读 mmap 读取触发 SIGBUS，
    // 必须在校验阶段拒绝。快照路径额外校验，覆盖会话在导出期间被关闭的竞态。
    if state.any_open_source_matches(&resolved_path)
        || crate::access::paths_refer_to_same_file(&resolved_path, &snapshot.source_path)
        || crate::access::paths_refer_to_same_file(&resolved_path, &snapshot.source.path)
    {
        return Err(RpcError::invalid_input(
            "cannot export over the opened source file",
        ));
    }
    if !snapshot.validate_source() {
        return Err(RpcError::unavailable(FILE_VIEW_UNAVAILABLE));
    }
    let export_started = Instant::now();
    let file = fs::File::create(&resolved_path)
        .map_err(|e| RpcError::invalid_input(format!("cannot create export file: {e}")))?;
    let mut writer = std::io::BufWriter::new(file);
    let core_format = match format {
        ProtoExportFormat::Txt => CoreExportFormat::Txt,
        ProtoExportFormat::Json => CoreExportFormat::Json,
        ProtoExportFormat::Csv => CoreExportFormat::Csv,
    };
    let source_file = snapshot.source_stem();
    let options = ExportOptions {
        format: core_format,
        include_line_numbers,
        source_file: &source_file,
    };
    let result = match snapshot.write_export(&mut writer, Some(MAX_EXPORT_LINES), &options) {
        Ok(_) => match writer.flush() {
            Ok(()) => Ok(RpcResult::ExportLogs {
                success: true,
                path: Some(resolved_path.to_string_lossy().to_string()),
            }),
            Err(error) => Err(RpcError::internal(format!("export failed: {error}"))),
        },
        Err(error) => Err(map_export_error(error)),
    };
    if result.is_err() {
        drop(writer);
        let _ = fs::remove_file(&resolved_path);
    }
    state.record_stage_timing("export", Some(file_id), export_started.elapsed());
    result
}

/// 工作区搜索服务端资源上限：结果条数上限与单次枚举文件数上限。
/// 任一上限导致结果不完整时都必须返回 `truncated: true`。
const WORKSPACE_SEARCH_MAX_RESULTS: u64 = 5000;
const WORKSPACE_SEARCH_MAX_FILES: usize = 2000;
const WORKSPACE_SEARCH_STOP_CHECK_LINES: usize = 64;
const WORKSPACE_SEARCH_STOP_CHECK_BYTES: usize = 64 * 1024;

#[derive(Clone, Copy)]
struct WorkspaceSearchSpan {
    line: u64,
    start: usize,
    end: usize,
}

struct WorkspaceSearchJob {
    index: usize,
    path: PathBuf,
    max_spans: usize,
}

struct WorkspaceSearchFileScan {
    index: usize,
    source: Option<ScanSource>,
    spans: Vec<WorkspaceSearchSpan>,
    error: Option<String>,
}

struct WorkspaceSearchWorkerConfig {
    matcher: LineMatcher,
    root: PathBuf,
}

fn workspace_search_skipped(index: usize) -> WorkspaceSearchFileScan {
    WorkspaceSearchFileScan {
        index,
        source: None,
        spans: Vec::new(),
        error: None,
    }
}

/// 单文件扫描任务：轻量 mmap 扫描并按停止标志在检查点退出；不触碰未入选行的内容。
fn scan_workspace_file(
    job: WorkspaceSearchJob,
    config: &WorkspaceSearchWorkerConfig,
    stop: &AtomicBool,
) -> WorkspaceSearchFileScan {
    if stop.load(Ordering::Relaxed) {
        return workspace_search_skipped(job.index);
    }
    let open_path = if is_gzip_path(&job.path) {
        match materialize_gzip(&job.path, Some(&config.root)) {
            Ok(materialized) => materialized,
            Err(_) => return workspace_search_skipped(job.index),
        }
    } else {
        job.path.clone()
    };
    let Ok(source) = ScanSource::open(&open_path) else {
        return workspace_search_skipped(job.index);
    };
    if stop.load(Ordering::Relaxed) {
        return workspace_search_skipped(job.index);
    }
    let mut spans = Vec::new();
    let ascii_compatible = source.is_single_byte_line_break();
    let base_ptr = source.data().as_ptr() as usize;
    let mut check_lines = 0usize;
    let mut check_bytes = 0usize;
    for (idx, bytes) in source.raw_lines() {
        if check_lines >= WORKSPACE_SEARCH_STOP_CHECK_LINES
            || check_bytes >= WORKSPACE_SEARCH_STOP_CHECK_BYTES
        {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            check_lines = 0;
            check_bytes = 0;
        }
        let matched = if ascii_compatible {
            config
                .matcher
                .matches_bytes_with_encoding(bytes, true, source.encoding())
        } else {
            config.matcher.matches_text(&source.decode_line(bytes))
        };
        check_lines += 1;
        check_bytes += bytes.len() + 1;
        if matched {
            let start = bytes.as_ptr() as usize - base_ptr;
            spans.push(WorkspaceSearchSpan {
                line: idx + 1,
                start,
                end: start + bytes.len(),
            });
            if spans.len() >= job.max_spans {
                break;
            }
        }
    }
    WorkspaceSearchFileScan {
        index: job.index,
        source: Some(source),
        spans,
        error: None,
    }
}

fn workspace_search_panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        (*message).to_string()
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else {
        "unknown panic".to_string()
    }
}

fn execute_workspace_search(
    root: String,
    query: String,
    matcher: LineMatcher,
    paths: Vec<PathBuf>,
    file_scan_truncated: bool,
    max_results: usize,
    started: Instant,
) -> Result<WorkspaceSearchResultDto, RpcError> {
    if paths.is_empty() {
        return Ok(WorkspaceSearchResultDto {
            root: Some(root),
            query: Some(query),
            files: Vec::new(),
            total: 0,
            truncated: file_scan_truncated,
            duration_ms: Some(started.elapsed().as_millis() as u64),
            error: None,
        });
    }
    let worker_count = loglayer_core::parallel::current_worker_limit()
        .clamp(1, 32)
        .min(paths.len());
    let (job_tx, job_rx) = std::sync::mpsc::channel::<WorkspaceSearchJob>();
    let job_rx = Arc::new(Mutex::new(job_rx));
    let (result_tx, result_rx) = std::sync::mpsc::channel::<WorkspaceSearchFileScan>();
    let stop = Arc::new(AtomicBool::new(false));
    let config = Arc::new(WorkspaceSearchWorkerConfig {
        matcher,
        root: PathBuf::from(&root),
    });
    for _ in 0..worker_count {
        let job_rx = job_rx.clone();
        let result_tx = result_tx.clone();
        let stop = stop.clone();
        let config = config.clone();
        loglayer_core::parallel::spawn(move || loop {
            let job = {
                let guard = job_rx
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                guard.recv()
            };
            let Ok(job) = job else {
                break;
            };
            let index = job.index;
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                scan_workspace_file(job, &config, &stop)
            }))
            .unwrap_or_else(|payload| WorkspaceSearchFileScan {
                index,
                source: None,
                spans: Vec::new(),
                error: Some(workspace_search_panic_message(payload.as_ref())),
            });
            if result_tx.send(result).is_err() {
                break;
            }
        });
    }
    drop(result_tx);

    let mut next_new = 0usize;
    let mut deferred_gz: VecDeque<usize> = VecDeque::new();
    let mut next_merge = 0usize;
    let mut active = 0usize;
    let mut pending: BTreeMap<usize, WorkspaceSearchFileScan> = BTreeMap::new();
    let mut files = Vec::new();
    let mut total = 0usize;
    let mut truncated = file_scan_truncated;
    let stop_after_first_valid = file_scan_truncated;
    let mut halt = false;
    let mut fatal_error: Option<String> = None;

    loop {
        let window = if next_merge == 0 { 1 } else { worker_count };
        // 1) 已到达枚举前缀提交位置的 .gz 必须优先派发（即使窗口已满也不能漏掉 next_merge），
        //    从而推进有序归并并避免等待环。
        while !halt {
            let Some(&front) = deferred_gz.front() else {
                break;
            };
            if front > next_merge {
                break;
            }
            deferred_gz.pop_front();
            let max_spans = if total >= max_results {
                1
            } else {
                (max_results - total + 1).max(1)
            };
            let job = WorkspaceSearchJob {
                index: front,
                path: paths[front].clone(),
                max_spans,
            };
            if job_tx.send(job).is_err() {
                fatal_error = Some("workspace search job queue closed".to_string());
                break;
            }
            active += 1;
            break;
        }
        // 2) 窗口预算 = 已派发未回传 + 已回传待按序归并；避免早于 next_merge 的结果无限堆积。
        while !halt
            && fatal_error.is_none()
            && active + pending.len() < window
            && next_new < paths.len()
        {
            let candidate = next_new;
            if is_gzip_path(&paths[candidate]) && candidate > next_merge {
                deferred_gz.push_back(candidate);
                next_new += 1;
                continue;
            }
            next_new += 1;
            let max_spans = if total >= max_results {
                1
            } else {
                (max_results - total + 1).max(1)
            };
            let job = WorkspaceSearchJob {
                index: candidate,
                path: paths[candidate].clone(),
                max_spans,
            };
            if job_tx.send(job).is_err() {
                fatal_error = Some("workspace search job queue closed".to_string());
                break;
            }
            active += 1;
        }
        if fatal_error.is_some() || halt {
            break;
        }
        if active == 0 {
            // 全部已派发结果都已按序归并（或无法继续），完成。
            break;
        }
        let Ok(result) = result_rx.recv() else {
            fatal_error = Some("workspace search worker channel closed".to_string());
            break;
        };
        active -= 1;
        if let Some(error) = result.error {
            fatal_error = Some(error);
            stop.store(true, Ordering::Relaxed);
            break;
        }
        pending.insert(result.index, result);
        while !halt {
            let Some(file_result) = pending.remove(&next_merge) else {
                break;
            };
            next_merge += 1;
            let Some(source) = file_result.source else {
                continue;
            };
            let mut matches = Vec::new();
            for span in file_result.spans {
                // 仅当已收满上限后确实还有下一条匹配时才标记截断；
                // 恰好等于上限且无更多匹配不得误报。
                if total >= max_results {
                    truncated = true;
                    halt = true;
                    stop.store(true, Ordering::Relaxed);
                    break;
                }
                let bytes = &source.data()[span.start..span.end];
                let content = loglayer_core::render::clean_and_truncate_line(
                    &source.decode_line(bytes),
                    loglayer_core::render::VIEW_LINE_MAX_BYTES,
                    true,
                );
                matches.push(WorkspaceSearchMatch {
                    line: span.line,
                    content,
                });
                total += 1;
            }
            if !matches.is_empty() {
                let path = &paths[file_result.index];
                files.push(WorkspaceSearchFile {
                    path: path.to_string_lossy().to_string(),
                    name: path
                        .file_name()
                        .map(|name| name.to_string_lossy().to_string())
                        .unwrap_or_default(),
                    matches,
                });
            }
            if stop_after_first_valid {
                truncated = true;
                halt = true;
                stop.store(true, Ordering::Relaxed);
            }
        }
        if halt {
            while active > 0 {
                if result_rx.recv().is_ok() {
                    active -= 1;
                } else {
                    break;
                }
            }
            break;
        }
    }
    drop(job_tx);

    if let Some(error) = fatal_error {
        return Err(RpcError::internal(format!(
            "workspace search job failed: {error}"
        )));
    }
    Ok(WorkspaceSearchResultDto {
        root: Some(root),
        query: Some(query),
        files,
        total: total as u64,
        truncated,
        duration_ms: Some(started.elapsed().as_millis() as u64),
        error: None,
    })
}

async fn search_workspace_impl(
    root: String,
    query: String,
    regex: bool,
    case_sensitive: bool,
    whole_word: bool,
    max_results: u64,
) -> Result<WorkspaceSearchResultDto, RpcError> {
    let started = Instant::now();
    if root.is_empty() || !Path::new(&root).is_dir() {
        return Err(RpcError::invalid_input(
            "workspace directory does not exist",
        ));
    }
    // 请求上限允许为 0（返回空结果并按实际匹配标记截断），仅对上限做服务端资源封顶。
    let max_results = max_results.min(WORKSPACE_SEARCH_MAX_RESULTS) as usize;
    if query.is_empty() {
        return Ok(WorkspaceSearchResultDto {
            root: Some(root),
            query: Some(query),
            files: Vec::new(),
            total: 0,
            truncated: false,
            duration_ms: Some(0),
            error: None,
        });
    }
    let trimmed_query = query.clone();
    tokio::task::spawn_blocking(move || {
        let matcher =
            LineMatcher::compile(&trimmed_query, regex, case_sensitive, whole_word, false)
                .map_err(|e| match e {
                    CoreError::InvalidPattern(detail) => {
                        RpcError::invalid_input(format!("搜索表达式无效: {detail}"))
                    }
                    other => map_core_error(other, ""),
                })?;
        let mut paths = Vec::new();
        let file_scan_truncated =
            crate::walk_workspace_files(Path::new(&root), &mut paths, WORKSPACE_SEARCH_MAX_FILES);
        execute_workspace_search(
            root,
            trimmed_query,
            matcher,
            paths,
            file_scan_truncated,
            max_results,
            started,
        )
    })
    .await
    .map_err(|e| RpcError::internal(format!("workspace search job failed: {e}")))?
}

fn cancel_session_jobs(session_arc: &Arc<Mutex<Session>>) {
    if let Ok(mut session) = session_arc.lock() {
        session.job_seq += 1;
        if let Some(token) = session.active_cancel.take() {
            token.cancel();
        }
        session.watch_job_seq += 1;
        if let Some(token) = session.watch_cancel.take() {
            token.cancel();
        }
        session.stats_seq += 1;
        if let Some(token) = session.stats_cancel.take() {
            token.cancel();
        }
        session.stats_cache = None;
    }
}

fn cleanup_failed_open(session: &Session) {
    if session.compressed {
        let path = &session.source.path;
        if path
            .components()
            .any(|component| component.as_os_str() == "decompressed")
        {
            let _ = fs::remove_file(path);
        }
    }
}

fn take_session_cancel(state: &AppState, file_id: &str) -> Option<Arc<Mutex<Session>>> {
    let removed = state.sessions.lock().unwrap().remove(file_id);
    if let Some(arc) = &removed {
        let mut session = arc.lock().unwrap();
        session.job_seq += 1;
        if let Some(token) = session.active_cancel.take() {
            token.cancel();
        }
        session.watch_job_seq += 1;
        if let Some(token) = session.watch_cancel.take() {
            token.cancel();
        }
        session.stats_seq += 1;
        if let Some(token) = session.stats_cancel.take() {
            token.cancel();
        }
        session.stats_cache = None;
    }
    removed
}

fn register_pending_open(state: &AppState, file_id: &str, request_id: &str) -> CancelToken {
    let token = CancelToken::new();
    let mut pending = state.pending_opens.lock().unwrap();
    if let Some(previous) = pending.insert(
        file_id.to_string(),
        PendingOpen {
            request_id: request_id.to_string(),
            cancel: token.clone(),
        },
    ) {
        previous.cancel.cancel();
    }
    token
}

fn clear_pending_open(state: &AppState, file_id: &str, request_id: &str) {
    let mut pending = state.pending_opens.lock().unwrap();
    let matches = pending
        .get(file_id)
        .map(|entry| entry.request_id == request_id)
        .unwrap_or(false);
    if matches {
        pending.remove(file_id);
    }
}


#[cfg(test)]
type SummaryBuildGate = (
    std::sync::mpsc::Sender<()>,
    std::sync::mpsc::Receiver<()>,
);

#[cfg(test)]
static SUMMARY_BUILD_GATE: Mutex<Option<SummaryBuildGate>> = Mutex::new(None);

/// 测试同步门：在摘要构建完成、写回缓存前暂停一次，用于确定性地制造“在途任务 + watch 追加”交错。
#[cfg(test)]
fn wait_test_summary_build_gate() {
    let gate = SUMMARY_BUILD_GATE.lock().unwrap().take();
    if let Some((entered, release)) = gate {
        let _ = entered.send(());
        let _ = release.recv();
    }
}

#[cfg(test)]
mod stats_test_hook {
    use std::collections::HashMap;
    use std::sync::mpsc;
    use std::sync::Mutex;
    use std::time::Duration;

    /// 发布前暂停门：按 file_id 隔离，供并行测试各自使用独立通道。
    static PUBLISH_GATE: Mutex<Option<HashMap<String, (mpsc::Sender<()>, mpsc::Receiver<()>)>>> =
        Mutex::new(None);
    /// 任务完成信号：按 (file_id, stats_seq) 隔离。
    static DONE_GATE: Mutex<Option<HashMap<(String, u64), mpsc::Sender<()>>>> = Mutex::new(None);
    /// 统计计算分支触发计数：按 file_id 隔离，供确定性断言缓存命中未调用计算。
    static COMPUTE_COUNTS: Mutex<Option<HashMap<String, u64>>> = Mutex::new(None);

    pub fn record_compute(file_id: &str) {
        let mut guard = COMPUTE_COUNTS.lock().unwrap();
        *guard
            .get_or_insert_with(HashMap::new)
            .entry(file_id.to_string())
            .or_insert(0) += 1;
    }

    pub fn compute_count(file_id: &str) -> u64 {
        COMPUTE_COUNTS
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|map| map.get(file_id))
            .copied()
            .unwrap_or(0)
    }

    pub fn reset_compute_count(file_id: &str) {
        if let Some(map) = COMPUTE_COUNTS.lock().unwrap().as_mut() {
            map.remove(file_id);
        }
    }

    pub struct DoneGuard {
        file_id: String,
        seq: u64,
    }

    impl Drop for DoneGuard {
        fn drop(&mut self) {
            let tx = {
                let mut guard = DONE_GATE.lock().unwrap();
                guard
                    .as_mut()
                    .and_then(|map| map.remove(&(self.file_id.clone(), self.seq)))
            };
            if let Some(tx) = tx {
                let _ = tx.send(());
            }
        }
    }

    pub fn done_guard(file_id: &str, seq: u64) -> DoneGuard {
        DoneGuard {
            file_id: file_id.to_string(),
            seq,
        }
    }

    pub fn arm_publish_gate(file_id: &str) -> (mpsc::Receiver<()>, mpsc::Sender<()>) {
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        PUBLISH_GATE
            .lock()
            .unwrap()
            .get_or_insert_with(HashMap::new)
            .insert(file_id.to_string(), (entered_tx, release_rx));
        (entered_rx, release_tx)
    }

    pub fn wait_publish_gate(file_id: &str) {
        let gate = PUBLISH_GATE
            .lock()
            .unwrap()
            .as_mut()
            .and_then(|map| map.remove(file_id));
        if let Some((entered, release)) = gate {
            let _ = entered.send(());
            let _ = release.recv_timeout(Duration::from_secs(5));
        }
    }

    pub fn arm_done(file_id: &str, seq: u64) -> mpsc::Receiver<()> {
        let (done_tx, done_rx) = mpsc::channel();
        DONE_GATE
            .lock()
            .unwrap()
            .get_or_insert_with(HashMap::new)
            .insert((file_id.to_string(), seq), done_tx);
        done_rx
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp_log(content: &str) -> tempfile::NamedTempFile {
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all(content.as_bytes()).unwrap();
        f.flush().unwrap();
        f
    }

    async fn open_via_host(host: &Arc<WorkspaceHost>, file_id: &str, path: &str) {
        let (_, result) = host
            .execute(
                "open-1",
                None,
                RpcCommand::OpenFile {
                    file_id: file_id.to_string(),
                    path: path.to_string(),
                    encoding: None,
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(result, RpcResult::FileInfo { .. }));
    }

    fn relative_latest_layer(value: &str) -> loglayer_protocol::LayerDto {
        loglayer_protocol::LayerDto {
            id: "rt".into(),
            kind: "RELATIVE_TIME_FILTER".into(),
            name: "relative-latest".into(),
            enabled: true,
            is_locked: None,
            is_collapsed: None,
            is_system_managed: None,
            group_id: None,
            config: BTreeMap::from([
                ("unit".to_string(), json!("hours")),
                ("value".to_string(), json!(value)),
                ("anchor".to_string(), json!("latest")),
                ("exclude_older".to_string(), json!(true)),
            ]),
        }
    }

    #[tokio::test]
    async fn relative_time_latest_reuses_cached_plan_for_same_source_version() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file = temp_log(
            "2026-01-01 10:00:00 INFO older line\n2026-01-01 12:00:00 ERROR latest line\n",
        );
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;

        let command = view_layers(vec![relative_latest_layer("1")], None);
        host.execute("rt-view-1", None, command.clone(), None)
            .await
            .unwrap();
        let snapshot = host.snapshot().await.unwrap();
        let visible = snapshot
            .open_files
            .iter()
            .find(|f| f.file_id == "f")
            .map(|f| f.visible_len)
            .unwrap_or(0);
        assert_eq!(visible, 1, "anchor=latest 最近 1 小时：10:00 旧行隐藏，12:00 最新行可见");
        host.execute("rt-view-2", None, command, None)
            .await
            .unwrap();
        let diag = diagnostics_via_host(&host).await;
        assert_eq!(
            diag.cache_stats["pipeline"].computed, 1,
            "anchor=latest 相对时间过滤对同一源版本应可复用计划缓存"
        );
        assert_eq!(diag.cache_stats["pipeline"].memory_hit, 1);
    }

    fn time_filter_layer(start: &str, end: &str) -> loglayer_protocol::LayerDto {
        loglayer_protocol::LayerDto {
            id: "t".into(),
            kind: "TIME_RANGE_FILTER".into(),
            name: "time".into(),
            enabled: true,
            is_locked: None,
            is_collapsed: None,
            is_system_managed: None,
            group_id: None,
            config: BTreeMap::from([
                ("start_time".to_string(), json!(start)),
                ("end_time".to_string(), json!(end)),
                ("time_format".to_string(), json!("auto")),
                ("exclude_outside_range".to_string(), json!(true)),
            ]),
        }
    }

    #[tokio::test]
    async fn inflight_time_summary_build_does_not_poison_cache_after_append_watch() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file = temp_log(
            "2026-01-01 10:00:00 INFO old1\n2026-01-01 10:00:01 INFO old2\n",
        );
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;

        let (entered_tx, entered_rx) = std::sync::mpsc::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        *SUMMARY_BUILD_GATE.lock().unwrap() = Some((entered_tx, release_rx));

        let host_q1 = host.clone();
        let q1 = tokio::spawn(async move {
            host_q1
                .execute(
                    "q1",
                    None,
                    view_layers(
                        vec![time_filter_layer(
                            "2026-01-01 13:00:00",
                            "2026-01-01 14:00:00",
                        )],
                        None,
                    ),
                    None,
                )
                .await
        });

        tokio::task::spawn_blocking(move || {
            entered_rx
                .recv_timeout(std::time::Duration::from_secs(10))
                .expect("q1 should reach the summary build gate")
        })
        .await
        .unwrap();

        {
            let mut handle = std::fs::OpenOptions::new()
                .append(true)
                .open(file.path())
                .unwrap();
            handle
                .write_all(b"2026-01-01 12:30:00 INFO appended\n")
                .unwrap();
            handle.flush().unwrap();
        }
        let (_, watch_result) = host
            .execute(
                "watch-1",
                None,
                RpcCommand::CheckFileWatch { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        match watch_result {
            RpcResult::FileWatch { status } => assert_eq!(status.state, WatchState::Ready),
            other => panic!("unexpected watch result: {other:?}"),
        }

        release_tx.send(()).unwrap();
        assert!(
            q1.await.unwrap().is_err(),
            "旧源版本的在途查询必须因 watch 刷新而被拒绝提交"
        );

        host.execute(
            "q2",
            None,
            view_layers(
                vec![time_filter_layer(
                    "2026-01-01 12:00:00",
                    "2026-01-01 13:00:00",
                )],
                None,
            ),
            None,
        )
        .await
        .unwrap();
        let snapshot = host.snapshot().await.unwrap();
        let visible = snapshot
            .open_files
            .iter()
            .find(|f| f.file_id == "f")
            .map(|f| f.visible_len)
            .unwrap_or(0);
        assert_eq!(
            visible, 1,
            "新源版本查询必须看到追加的范围内行，不得复用旧源版本摘要跳过该块"
        );
    }

    fn layer_filter(query: &str) -> loglayer_protocol::LayerDto {
        loglayer_protocol::LayerDto {
            id: "l1".into(),
            kind: "FILTER".into(),
            name: "filter".into(),
            enabled: true,
            is_locked: None,
            is_collapsed: None,
            is_system_managed: None,
            group_id: None,
            config: BTreeMap::from([("query".to_string(), json!(query))]),
        }
    }

    fn view_layers(layers: Vec<loglayer_protocol::LayerDto>, search: Option<SearchConfigDto>) -> RpcCommand {
        RpcCommand::ApplyView {
            file_id: "f".into(),
            layers,
            search,
        }
    }

    #[tokio::test]
    async fn open_file_emits_indexing_progress_and_failure_error() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file = temp_log("alpha\nbeta\n");
        let mut events = state.rpc_events.subscribe();
        let (_, opened) = host
            .execute(
                "open-progress",
                None,
                RpcCommand::OpenFile {
                    file_id: "f".into(),
                    path: file.path().to_string_lossy().to_string(),
                    encoding: None,
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(opened, RpcResult::FileInfo { .. }));
        let mut indexing_started = false;
        let mut percents = Vec::new();
        let mut file_loaded = false;
        while let Ok(event) = events.try_recv() {
            match event.event {
                loglayer_protocol::RpcEventKind::OperationStarted { file_id, operation }
                    if file_id == "f" && operation == "indexing" =>
                {
                    indexing_started = true;
                }
                loglayer_protocol::RpcEventKind::OperationProgress {
                    file_id,
                    operation,
                    percent,
                } if file_id == "f" && operation == "indexing" => {
                    percents.push(percent);
                }
                loglayer_protocol::RpcEventKind::FileLoaded { file, .. }
                    if file.file_id == "f" =>
                {
                    file_loaded = true;
                }
                _ => {}
            }
        }
        assert!(indexing_started, "打开文件必须发出 operationStarted(indexing)");
        assert!(file_loaded, "打开成功必须发出 fileLoaded");
        assert_eq!(
            percents.last().copied(),
            Some(100),
            "索引进度必须到达 100%: {percents:?}"
        );
        assert!(
            percents.windows(2).all(|pair| pair[0] <= pair[1]),
            "索引进度必须单调不减: {percents:?}"
        );

        // 打开失败也必须发 operationError(indexing)，前端据此清除索引进度态。
        let mut failed_events = state.rpc_events.subscribe();
        let missing = host
            .execute(
                "open-missing-progress",
                None,
                RpcCommand::OpenFile {
                    file_id: "missing".into(),
                    path: file.path().with_file_name("missing.log").to_string_lossy().to_string(),
                    encoding: None,
                },
                None,
            )
            .await;
        assert!(missing.is_err());
        let mut failed_started = false;
        let mut failed_error = false;
        while let Ok(event) = failed_events.try_recv() {
            match event.event {
                loglayer_protocol::RpcEventKind::OperationStarted { file_id, operation }
                    if file_id == "missing" && operation == "indexing" =>
                {
                    failed_started = true;
                }
                loglayer_protocol::RpcEventKind::OperationError {
                    file_id,
                    operation,
                    error,
                } if file_id == "missing" && operation == "indexing" => {
                    failed_error = error.message.contains("file not found")
                        || error.context.get("fileId").map(String::as_str) == Some("missing");
                }
                _ => {}
            }
        }
        assert!(failed_started, "失败路径也应先发 operationStarted(indexing)");
        assert!(failed_error, "失败路径必须发 operationError(indexing) 清理索引状态");
    }

    #[tokio::test]
    async fn open_failure_leaves_state_and_revision_unchanged() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let before = host.snapshot().await.unwrap();
        assert_eq!(before.workspace_revision, 0);
        assert!(before.open_files.is_empty());

        let missing = state
            .workspace_dir
            .lock()
            .unwrap()
            .clone()
            .unwrap_or_else(|| std::env::temp_dir());
        let missing_path = missing.join("definitely-not-a-log-xyz.log");
        let error = host
            .execute(
                "bad-open",
                None,
                RpcCommand::OpenFile {
                    file_id: "f".into(),
                    path: missing_path.to_string_lossy().to_string(),
                    encoding: None,
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(error.code, RpcErrorCode::InvalidInput);
        let after = host.snapshot().await.unwrap();
        assert_eq!(after.workspace_revision, before.workspace_revision);
        assert!(after.open_files.is_empty());

        // 非法视图配置失败不改变现有图层/结果/revision
        let file = temp_log("alpha\nbeta\ngamma\n");
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;
        let state_after_open = host.snapshot().await.unwrap();
        let rev_open = state_after_open.workspace_revision;
        let (_, result) = host
            .execute(
                "apply-good",
                None,
                view_layers(vec![layer_filter("beta")], None),
                None,
            )
            .await
            .unwrap();
        assert!(matches!(result, RpcResult::Ack { ok: true }));
        let rev_good = host.snapshot().await.unwrap().workspace_revision;
        assert!(rev_good > rev_open);

        let bad_cmd = view_layers(
            vec![loglayer_protocol::LayerDto {
                id: "bad".into(),
                kind: "FILTER".into(),
                name: "bad".into(),
                enabled: true,
                is_locked: None,
                is_collapsed: None,
                is_system_managed: None,
                group_id: None,
                config: BTreeMap::from([
                    ("query".to_string(), json!("(")),
                    ("regex".to_string(), json!(true)),
                ]),
            }],
            None,
        );
        let error = host.execute("apply-bad", None, bad_cmd, None).await.unwrap_err();
        assert_eq!(error.code, RpcErrorCode::InvalidInput);
        let snapshot = host.snapshot().await.unwrap();
        assert_eq!(snapshot.workspace_revision, rev_good);
        let file = &snapshot.open_files[0];
        assert_eq!(file.visible_len, 1);
        assert_eq!(file.layers[0].id, "l1");
    }

    #[tokio::test]
    async fn open_validation_error_mapping_matches_legacy_rpc_contract() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let dir = tempfile::tempdir().unwrap();
        let binary = dir.path().join("binary.bin");
        std::fs::write(&binary, b"GIF87a binary payload\n").unwrap();

        let error = host
            .execute(
                "open-binary",
                None,
                RpcCommand::OpenFile {
                    file_id: "bin".into(),
                    path: binary.to_string_lossy().to_string(),
                    encoding: None,
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(error.code, RpcErrorCode::BinaryFile);
        assert_eq!(error.message, "binary file");
        assert_eq!(
            error.context.get("code").map(String::as_str),
            Some("binary_file")
        );
        assert_eq!(
            error.context.get("status").map(String::as_str),
            Some("binary")
        );
        let inspection = error.inspection.expect("binary error must carry inspection");
        assert_eq!(inspection.status, "binary");
        assert!(inspection.snapshot.is_some(), "非法/二进制完整检查必须带快照");
        assert!(host.snapshot().await.unwrap().open_files.is_empty());
        assert!(!dir.path().join(".loglayer").exists());

        let valid = dir.path().join("valid.log");
        std::fs::write(&valid, b"alpha\nbeta\n").unwrap();
        let unsupported = host
            .execute(
                "open-unsupported",
                None,
                RpcCommand::OpenFile {
                    file_id: "unsupported".into(),
                    path: valid.to_string_lossy().to_string(),
                    encoding: Some("definitely-not-an-encoding".into()),
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(unsupported.code, RpcErrorCode::InvalidInput);
        assert_eq!(unsupported.message, "definitely-not-an-encoding");
        assert!(unsupported.inspection.is_none());
        assert!(host.snapshot().await.unwrap().open_files.is_empty());

        open_via_host(&host, "enc", valid.to_str().unwrap()).await;
        let before = state.file_snapshot("enc").unwrap();
        let switch_error = host
            .execute(
                "switch-unsupported",
                None,
                RpcCommand::SetFileEncoding {
                    file_id: "enc".into(),
                    encoding: "definitely-not-an-encoding".into(),
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(switch_error.code, RpcErrorCode::InvalidInput);
        assert_eq!(switch_error.message, "definitely-not-an-encoding");
        let after = state.file_snapshot("enc").unwrap();
        assert_eq!(after.encoding, before.encoding);
        assert_eq!(after.line_count, before.line_count);
        assert_eq!(after.name, before.name);
    }

    #[tokio::test]
    async fn expected_revision_conflict_is_rejected_without_mutation() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let file = temp_log("one\ntwo\n");
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;
        let current = host.snapshot().await.unwrap().workspace_revision;
        let error = host
            .execute(
                "stale-write",
                Some(current.saturating_sub(1)),
                view_layers(vec![layer_filter("one")], None),
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(error.code, RpcErrorCode::Conflict);
        assert_eq!(
            error.context.get("currentRevision").map(String::as_str),
            Some(current.to_string().as_str())
        );
        let snapshot = host.snapshot().await.unwrap();
        assert_eq!(snapshot.workspace_revision, current);
        assert!(snapshot.open_files[0].layers.is_empty());
    }

    #[tokio::test]
    async fn intermediate_state_is_invisible_until_open_commits() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let mut content = String::new();
        for i in 0..400_000 {
            content.push_str(&format!("2024-01-15 10:00:00 INFO line {i} payload payload\n"));
        }
        let file = temp_log(&content);
        let path = file.path().to_str().unwrap().to_string();
        let host_clone = host.clone();
        let open_task = tokio::spawn(async move {
            host_clone
                .execute(
                    "open-big",
                    None,
                    RpcCommand::OpenFile {
                        file_id: "f".into(),
                        path,
                        encoding: None,
                    },
                    None,
                )
                .await
        });
        // 让 actor 先收到 OpenFile 并启动准备任务
        tokio::task::yield_now().await;
        let during = host.snapshot().await.unwrap();
        assert!(during.open_files.is_empty(), "未提交的会话不可见");
        let result = open_task.await.unwrap().unwrap();
        assert!(matches!(result.1, RpcResult::FileInfo { .. }));
        let after = host.snapshot().await.unwrap();
        assert_eq!(after.open_files.len(), 1);
        assert!(after.workspace_revision >= 1);
    }

    #[tokio::test]
    async fn concurrent_view_requests_discard_superseded_result() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let mut content = String::new();
        for i in 0..300_000 {
            let group = if i < 150_000 { "alpha" } else { "beta" };
            content.push_str(&format!("{group} payload {i}\n"));
        }
        let file = temp_log(&content);
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;
        let mut events = host.state().rpc_events.subscribe();
        let host1 = host.clone();
        let first = tokio::spawn(async move {
            host1
                .execute(
                    "req-1",
                    None,
                    view_layers(vec![layer_filter("alpha")], None),
                    None,
                )
                .await
        });
        // 等第一个任务已经启动
        let mut started = false;
        while let Ok(event) = events.recv().await {
            if matches!(event.event, loglayer_protocol::RpcEventKind::OperationStarted { .. }) {
                started = true;
                break;
            }
        }
        assert!(started);
        let second = host
            .execute(
                "req-2",
                None,
                view_layers(vec![layer_filter("beta")], None),
                None,
            )
            .await
            .unwrap();
        assert!(matches!(second.1, RpcResult::Ack { ok: true }));
        let first_result = first.await.unwrap();
        assert!(first_result.is_err(), "被新请求取代的旧任务不得提交");
        let error = first_result.unwrap_err();
        assert!(matches!(error.code, RpcErrorCode::Cancelled | RpcErrorCode::Stale));
        let snapshot = host.snapshot().await.unwrap();
        assert_eq!(snapshot.open_files[0].visible_len, 150_000);
        assert_eq!(snapshot.open_files[0].match_count, 0);
        assert_eq!(snapshot.open_files[0].layers[0].config["query"], json!("beta"));
    }

    #[tokio::test]
    async fn close_while_open_in_flight_cancels_and_does_not_commit() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let mut content = String::new();
        for i in 0..500_000 {
            content.push_str(&format!(
                "2024-01-15 10:00:00 INFO line {i} payload payload payload\n"
            ));
        }
        let file = temp_log(&content);
        let path = file.path().to_string_lossy().to_string();
        let host_clone = host.clone();
        let open_task = tokio::spawn(async move {
            host_clone
                .execute(
                    "open-pending",
                    None,
                    RpcCommand::OpenFile {
                        file_id: "f".into(),
                        path,
                        encoding: None,
                    },
                    None,
                )
                .await
        });
        tokio::task::yield_now().await;
        let close = host
            .execute(
                "close-pending",
                None,
                RpcCommand::CloseFile { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        assert!(
            matches!(close.1, RpcResult::Ack { ok: true }),
            "关闭待打开文件应被接受: {close:?}"
        );
        let result = open_task.await.unwrap();
        assert!(result.is_err(), "关闭后打开任务不得提交: {result:?}");
        let snapshot = host.snapshot().await.unwrap();
        assert!(
            snapshot.open_files.is_empty(),
            "关闭待打开文件后不得出现在打开列表"
        );
    }

    #[tokio::test]
    async fn close_during_processing_does_not_pollute_reopened_session() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let mut content = String::new();
        for i in 0..200_000 {
            content.push_str(&format!("old line {i} ERROR\n"));
        }
        let file = temp_log(&content);
        let path = file.path().to_str().unwrap().to_string();
        open_via_host(&host, "f", &path).await;
        let mut events = host.state().rpc_events.subscribe();
        let host1 = host.clone();
        let processing = tokio::spawn(async move {
            host1
                .execute(
                    "req-slow",
                    None,
                    view_layers(vec![layer_filter("ERROR")], None),
                    None,
                )
                .await
        });
        let mut started = false;
        while let Ok(event) = events.recv().await {
            if matches!(event.event, loglayer_protocol::RpcEventKind::OperationStarted { .. }) {
                started = true;
                break;
            }
        }
        assert!(started);
        let close = host
            .execute(
                "req-close",
                None,
                RpcCommand::CloseFile { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(close.1, RpcResult::Ack { ok: true }));
        let old = processing.await.unwrap();
        assert!(old.is_err(), "已关闭会话的迟到结果不得提交");
        assert!(host.snapshot().await.unwrap().open_files.is_empty());

        // 重开同路径（不同源版本）后只看到新内容
        std::fs::write(&path, "new line\n").unwrap();
        open_via_host(&host, "f", &path).await;
        let snapshot = host.snapshot().await.unwrap();
        assert_eq!(snapshot.open_files.len(), 1);
        assert_eq!(snapshot.open_files[0].line_count, 1);
        assert_eq!(snapshot.open_files[0].visible_len, 1);
        assert!(snapshot.open_files[0].layers.is_empty());
    }

    #[tokio::test]
    async fn workspace_switch_discards_late_open_commit() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let mut content = String::new();
        for i in 0..500_000 {
            content.push_str(&format!("2024-01-15 10:00:00 INFO line {i} payload payload payload\n"));
        }
        let file = temp_log(&content);
        let path = file.path().to_string_lossy().to_string();
        let workspace_dir = tempfile::tempdir().unwrap();
        let host_clone = host.clone();
        let open_task = tokio::spawn(async move {
            host_clone
                .execute(
                    "open-late",
                    None,
                    RpcCommand::OpenFile {
                        file_id: "f".into(),
                        path,
                        encoding: None,
                    },
                    None,
                )
                .await
        });
        tokio::task::yield_now().await;
        let switch = host
            .execute(
                "switch-ws",
                None,
                RpcCommand::OpenWorkspace {
                    folder_path: workspace_dir.path().to_string_lossy().to_string(),
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(switch.1, RpcResult::Ack { ok: true }));
        let late = open_task.await.unwrap();
        assert!(late.is_err(), "late open after workspace switch must be rejected");
        assert_eq!(late.unwrap_err().code, RpcErrorCode::Stale);
        assert!(host.snapshot().await.unwrap().open_files.is_empty());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn watch_unavailable_state_persists_until_file_recovers() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.log");
        std::fs::write(&path, "alpha\nbeta\n").unwrap();
        open_via_host(&host, "f", path.to_str().unwrap()).await;

        std::fs::remove_file(&path).unwrap();
        let (_, missing) = host
            .execute(
                "watch-missing",
                None,
                RpcCommand::CheckFileWatch { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        match missing {
            RpcResult::FileWatch { status } => {
                assert_eq!(status.state, WatchState::Unavailable);
            }
            other => panic!("unexpected watch result: {other:?}"),
        }
        let (_, info) = host
            .execute(
                "info-missing",
                None,
                RpcCommand::GetFileInfo { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        match info {
            RpcResult::FileInfo { file } => {
                assert_eq!(
                    file.watch.expect("file watch status").state,
                    WatchState::Unavailable,
                    "不可访问状态必须持久化在会话快照中"
                );
            }
            other => panic!("unexpected info result: {other:?}"),
        }

        std::fs::write(&path, "alpha\nbeta\ngamma\n").unwrap();
        let (_, restored) = host
            .execute(
                "watch-restored",
                None,
                RpcCommand::CheckFileWatch { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        match restored {
            RpcResult::FileWatch { status } => assert_eq!(status.state, WatchState::Ready),
            other => panic!("unexpected restored watch result: {other:?}"),
        }
        let (_, info2) = host
            .execute(
                "info-restored",
                None,
                RpcCommand::GetFileInfo { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        match info2 {
            RpcResult::FileInfo { file } => {
                assert_eq!(file.watch.expect("file watch status").state, WatchState::Ready);
                assert_eq!(file.line_count, 3);
            }
            other => panic!("unexpected info result: {other:?}"),
        }
    }

    async fn wait_stats_event(
        events: &mut tokio::sync::broadcast::Receiver<loglayer_protocol::RpcEvent>,
        file_id: &str,
    ) -> BTreeMap<String, LayerStatsDto> {
        loop {
            let event = tokio::time::timeout(std::time::Duration::from_secs(5), events.recv())
                .await
                .expect("等待 statsFinished 超时")
                .expect("事件通道关闭");
            if let loglayer_protocol::RpcEventKind::StatsFinished {
                file_id: event_file,
                stats,
            } = event.event
            {
                if event_file == file_id {
                    return stats;
                }
            }
        }
    }

    #[tokio::test]
    async fn stats_events_follow_applied_view_and_decorations() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file = temp_log(
            "ERROR Database Timeout\nERROR Database\nINFO Database\nERROR Timeout\nERROR Other\n",
        );
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;
        let mut events = state.rpc_events.subscribe();

        let highlight = loglayer_protocol::LayerDto {
            id: "l2".into(),
            kind: "HIGHLIGHT".into(),
            name: "Database".into(),
            enabled: true,
            is_locked: None,
            is_collapsed: None,
            is_system_managed: None,
            group_id: None,
            config: BTreeMap::from([("query".to_string(), json!("Database"))]),
        };
        let (_, applied) = host
            .execute(
                "stats-view",
                None,
                view_layers(
                    vec![layer_filter("ERROR"), highlight],
                    Some(SearchConfigDto {
                        query: "Database".into(),
                        regex: false,
                        case_sensitive: false,
                        whole_word: false,
                        mode: SearchMode::Highlight,
                        include_hidden: false,
                    }),
                ),
                None,
            )
            .await
            .unwrap();
        assert!(matches!(applied, RpcResult::Ack { ok: true }));
        let stats = wait_stats_event(&mut events, "f").await;
        assert_eq!(stats.get("l1").map(|s| s.count), Some(4));
        assert_eq!(stats.get("l2").map(|s| s.count), Some(2));
        assert_eq!(stats.get("search").map(|s| s.count), Some(3));
        assert_eq!(stats["l1"].distribution.len(), 20);

        let decoration = loglayer_protocol::LayerDto {
            id: "h2".into(),
            kind: "HIGHLIGHT".into(),
            name: "Timeout".into(),
            enabled: true,
            is_locked: None,
            is_collapsed: None,
            is_system_managed: None,
            group_id: None,
            config: BTreeMap::from([("query".to_string(), json!("Timeout"))]),
        };
        let (_, decorated) = host
            .execute(
                "stats-deco",
                None,
                RpcCommand::SetDecorations {
                    file_id: "f".into(),
                    layers: vec![decoration],
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(decorated, RpcResult::Ack { ok: true }));
        let next = wait_stats_event(&mut events, "f").await;
        assert!(
            !next.contains_key("l1") && !next.contains_key("l2"),
            "装饰层同步后统计不得保留已移除图层: {next:?}"
        );
        assert_eq!(next.get("h2").map(|s| s.count), Some(2));
        assert_eq!(
            next.get("search").map(|s| s.count),
            Some(3),
            "当前搜索统计应随图层统计一并刷新"
        );
    }

    fn layer_highlight(id: &str, query: &str) -> loglayer_protocol::LayerDto {
        loglayer_protocol::LayerDto {
            id: id.into(),
            kind: "HIGHLIGHT".into(),
            name: query.into(),
            enabled: true,
            is_locked: None,
            is_collapsed: None,
            is_system_managed: None,
            group_id: None,
            config: BTreeMap::from([("query".to_string(), json!(query))]),
        }
    }

    async fn wait_test_signal(rx: std::sync::mpsc::Receiver<()>) {
        tokio::task::spawn_blocking(move || {
            rx.recv_timeout(std::time::Duration::from_secs(5))
                .expect("等待统计测试钩子/完成信号超时")
        })
        .await
        .unwrap();
    }

    fn drain_stats_events(
        events: &mut tokio::sync::broadcast::Receiver<loglayer_protocol::RpcEvent>,
        file_id: &str,
    ) -> Vec<BTreeMap<String, LayerStatsDto>> {
        let mut out = Vec::new();
        while let Ok(event) = events.try_recv() {
            if let loglayer_protocol::RpcEventKind::StatsFinished {
                file_id: event_file,
                stats,
            } = event.event
            {
                if event_file == file_id {
                    out.push(stats);
                }
            }
        }
        out
    }

    #[tokio::test]
    async fn stats_publish_race_drops_stale_result_after_new_commit() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file_id = "stats-race";
        let file = temp_log(
            "ERROR Database one\nERROR Database two\nINFO Database three\nERROR other\n",
        );
        open_via_host(&host, file_id, file.path().to_str().unwrap()).await;
        let mut events = state.rpc_events.subscribe();

        let (entered_rx, release_tx) = stats_test_hook::arm_publish_gate(file_id);
        let (_, applied) = host
            .execute(
                "race-old",
                None,
                RpcCommand::ApplyView {
                    file_id: file_id.into(),
                    layers: vec![layer_highlight("old", "ERROR")],
                    search: None,
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(applied, RpcResult::Ack { ok: true }));
        wait_test_signal(entered_rx).await;

        let (old_seq, old_token) = {
            let session_arc = state.get_session(file_id).expect("session");
            let session = session_arc.lock().unwrap();
            (
                session.stats_seq,
                session.stats_cancel.clone().expect("stats_cancel token"),
            )
        };
        let old_done_rx = stats_test_hook::arm_done(file_id, old_seq);

        let (_, applied_new) = host
            .execute(
                "race-new",
                None,
                RpcCommand::ApplyView {
                    file_id: file_id.into(),
                    layers: vec![layer_highlight("new", "Database")],
                    search: None,
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(applied_new, RpcResult::Ack { ok: true }));
        assert!(old_token.is_cancelled(), "新提交必须取消旧统计令牌");

        release_tx.send(()).unwrap();
        wait_test_signal(old_done_rx).await;
        let stats = wait_stats_event(&mut events, file_id).await;
        assert!(stats.contains_key("new") && !stats.contains_key("old"));
        let stale_events = drain_stats_events(&mut events, file_id)
            .into_iter()
            .filter(|stats| stats.contains_key("old"))
            .count();
        assert_eq!(stale_events, 0, "新提交后不得再发布旧视图 StatsFinished");
    }

    #[tokio::test]
    async fn stats_cancel_cleaned_on_close_file() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file_id = "stats-close";
        let file = temp_log("ERROR Database\nINFO line\n");
        open_via_host(&host, file_id, file.path().to_str().unwrap()).await;
        let mut events = state.rpc_events.subscribe();
        let (entered_rx, release_tx) = stats_test_hook::arm_publish_gate(file_id);
        let (_, applied) = host
            .execute(
                "close-view",
                None,
                RpcCommand::ApplyView {
                    file_id: file_id.into(),
                    layers: vec![layer_highlight("h", "ERROR")],
                    search: None,
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(applied, RpcResult::Ack { ok: true }));
        wait_test_signal(entered_rx).await;
        let (old_seq, token) = {
            let session_arc = state.get_session(file_id).expect("session");
            let session = session_arc.lock().unwrap();
            (
                session.stats_seq,
                session.stats_cancel.clone().expect("stats_cancel token"),
            )
        };
        let done_rx = stats_test_hook::arm_done(file_id, old_seq);
        let (_, closed) = host
            .execute(
                "close-file",
                None,
                RpcCommand::CloseFile {
                    file_id: file_id.into(),
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(closed, RpcResult::Ack { ok: true }));
        assert!(token.is_cancelled(), "关闭文件必须取消统计令牌");
        assert!(state.get_session(file_id).is_none());
        release_tx.send(()).unwrap();
        wait_test_signal(done_rx).await;
        assert!(drain_stats_events(&mut events, file_id).is_empty());
    }

    #[tokio::test]
    async fn stats_cancel_cleaned_on_session_replacement() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file_id = "stats-replace";
        let file = temp_log("ERROR Database\nINFO line\n");
        let path = file.path().to_string_lossy().to_string();
        open_via_host(&host, file_id, &path).await;
        let mut events = state.rpc_events.subscribe();
        let (entered_rx, release_tx) = stats_test_hook::arm_publish_gate(file_id);
        let (_, applied) = host
            .execute(
                "replace-view",
                None,
                RpcCommand::ApplyView {
                    file_id: file_id.into(),
                    layers: vec![layer_highlight("h", "ERROR")],
                    search: None,
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(applied, RpcResult::Ack { ok: true }));
        wait_test_signal(entered_rx).await;
        let (old_seq, token) = {
            let session_arc = state.get_session(file_id).expect("session");
            let session = session_arc.lock().unwrap();
            (
                session.stats_seq,
                session.stats_cancel.clone().expect("stats_cancel token"),
            )
        };
        let done_rx = stats_test_hook::arm_done(file_id, old_seq);
        open_via_host(&host, file_id, &path).await;
        assert!(token.is_cancelled(), "替换旧会话必须取消统计令牌");
        release_tx.send(()).unwrap();
        wait_test_signal(done_rx).await;
        let stale_events = drain_stats_events(&mut events, file_id)
            .into_iter()
            .filter(|stats| stats.contains_key("h"))
            .count();
        assert_eq!(stale_events, 0, "旧会话统计不得在替换后发布");
    }

    #[tokio::test]
    async fn stats_cancel_cleaned_when_source_becomes_stale_without_new_view() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file_id = "stats-stale";
        let file = temp_log("ERROR Database\nINFO line\n");
        open_via_host(&host, file_id, file.path().to_str().unwrap()).await;
        let mut events = state.rpc_events.subscribe();
        let (entered_rx, release_tx) = stats_test_hook::arm_publish_gate(file_id);
        let (_, applied) = host
            .execute(
                "stale-view",
                None,
                RpcCommand::ApplyView {
                    file_id: file_id.into(),
                    layers: vec![layer_highlight("h", "ERROR")],
                    search: None,
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(applied, RpcResult::Ack { ok: true }));
        wait_test_signal(entered_rx).await;
        let (old_seq, token) = {
            let session_arc = state.get_session(file_id).expect("session");
            let session = session_arc.lock().unwrap();
            (
                session.stats_seq,
                session.stats_cancel.clone().expect("stats_cancel token"),
            )
        };
        let done_rx = stats_test_hook::arm_done(file_id, old_seq);
        std::fs::write(file.path(), b"INFO replaced\n").unwrap();
        let err = host
            .execute(
                "stale-read",
                None,
                RpcCommand::GetFileInfo {
                    file_id: file_id.into(),
                },
                None,
            )
            .await
            .expect_err("源改写后 GetFileInfo 必须返回 Stale");
        assert_eq!(err.code, RpcErrorCode::Stale);
        release_tx.send(()).unwrap();
        wait_test_signal(done_rx).await;
        assert!(token.is_cancelled(), "检测到 Stale 必须取消统计令牌");
        assert!(
            state
                .get_session(file_id)
                .unwrap()
                .lock()
                .unwrap()
                .stats_cancel
                .is_none(),
            "Stale 检测应取走统计令牌"
        );
        assert!(drain_stats_events(&mut events, file_id).is_empty());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn watch_refresh_publishes_updating_state_then_ready() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file = temp_log("alpha\n");
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;
        let mut events = state.rpc_events.subscribe();

        std::fs::OpenOptions::new()
            .append(true)
            .open(file.path())
            .unwrap()
            .write_all(b"beta\n")
            .unwrap();
        let (_, result) = host
            .execute(
                "watch-updating",
                None,
                RpcCommand::CheckFileWatch { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        match result {
            RpcResult::FileWatch { status } => assert_eq!(status.state, WatchState::Ready),
            other => panic!("unexpected watch result: {other:?}"),
        }

        let mut states = Vec::new();
        while let Ok(event) = events.try_recv() {
            if let loglayer_protocol::RpcEventKind::FileWatchUpdated { status } = event.event {
                states.push((status.state, status.revision, status.sequence));
            }
        }
        assert_eq!(
            states.iter().map(|(state, _, _)| *state).collect::<Vec<_>>(),
            vec![WatchState::Updating, WatchState::Ready],
            "监视刷新应先发布 updating 事件，再发布 ready 事件: {states:?}"
        );
        assert!(states[1].1 > states[0].1 && states[1].2 > states[0].2);
        let (_, info) = host
            .execute(
                "watch-info",
                None,
                RpcCommand::GetFileInfo { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        match info {
            RpcResult::FileInfo { file } => {
                assert_eq!(file.watch.expect("watch status").state, WatchState::Ready);
                assert_eq!(file.line_count, 2);
            }
            other => panic!("unexpected info: {other:?}"),
        }
    }

    #[tokio::test]
    async fn watch_status_transitions_emit_events_without_duplicates() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.log");
        let hidden = dir.path().join("app.log.hidden");
        std::fs::write(&path, "alpha\nbeta\n").unwrap();
        open_via_host(&host, "f", path.to_str().unwrap()).await;
        let mut events = state.rpc_events.subscribe();

        // 重命名移走文件（元数据不再可读）：ready -> unavailable 必须发一次事件
        std::fs::rename(&path, &hidden).unwrap();
        let (_, missing) = host
            .execute(
                "watch-missing-1",
                None,
                RpcCommand::CheckFileWatch { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        match missing {
            RpcResult::FileWatch { status } => {
                assert_eq!(status.state, WatchState::Unavailable);
            }
            other => panic!("unexpected watch result: {other:?}"),
        }
        let mut first = Vec::new();
        while let Ok(event) = events.try_recv() {
            if let loglayer_protocol::RpcEventKind::FileWatchUpdated { status } = event.event {
                first.push(status);
            }
        }
        assert_eq!(
            first.len(),
            1,
            "ready->unavailable 状态变化必须发恰好一次 FileWatchUpdated: {first:?}"
        );
        assert_eq!(first[0].state, WatchState::Unavailable);

        // 仍不可访问再次检查：状态未变化，不得重复广播事件
        let (_, still_missing) = host
            .execute(
                "watch-missing-2",
                None,
                RpcCommand::CheckFileWatch { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        match still_missing {
            RpcResult::FileWatch { status } => {
                assert_eq!(status.state, WatchState::Unavailable);
            }
            other => panic!("unexpected watch result: {other:?}"),
        }
        let mut duplicates = Vec::new();
        while let Ok(event) = events.try_recv() {
            if let loglayer_protocol::RpcEventKind::FileWatchUpdated { status } = event.event {
                duplicates.push(status);
            }
        }
        assert!(
            duplicates.is_empty(),
            "相邻两次 unavailable 不应重复发事件: {duplicates:?}"
        );

        // 原样移回（inode/size/mtime 不变）：走未变化快速路径恢复 ready，也必须发事件
        std::fs::rename(&hidden, &path).unwrap();
        let (_, recovered) = host
            .execute(
                "watch-recovered",
                None,
                RpcCommand::CheckFileWatch { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        match recovered {
            RpcResult::FileWatch { status } => {
                assert_eq!(status.state, WatchState::Ready);
            }
            other => panic!("unexpected watch result: {other:?}"),
        }
        let mut ready_events = Vec::new();
        while let Ok(event) = events.try_recv() {
            if let loglayer_protocol::RpcEventKind::FileWatchUpdated { status } = event.event {
                ready_events.push(status);
            }
        }
        assert_eq!(
            ready_events.len(),
            1,
            "unavailable->ready 快速路径恢复必须发恰好一次 FileWatchUpdated: {ready_events:?}"
        );
        assert_eq!(ready_events[0].state, WatchState::Ready);
        assert!(
            ready_events[0].revision > first[0].revision
                && ready_events[0].sequence > first[0].sequence,
            "恢复事件必须携带递增的 session revision/sequence"
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn unavailable_recovery_refreshes_same_size_mtime_rewrite() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.log");
        let hidden = dir.path().join("app.log.hidden");
        std::fs::write(&path, "alpha\n").unwrap();
        open_via_host(&host, "f", path.to_str().unwrap()).await;
        let old_mtime = std::fs::metadata(&path).unwrap().modified().unwrap();

        // 暂时不可访问：移走后 metadata 读取失败，状态持久化为 unavailable。
        std::fs::rename(&path, &hidden).unwrap();
        let (_, missing) = host
            .execute(
                "watch-missing-before-rewrite",
                None,
                RpcCommand::CheckFileWatch { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        match missing {
            RpcResult::FileWatch { status } => {
                assert_eq!(status.state, WatchState::Unavailable);
            }
            other => panic!("unexpected watch result: {other:?}"),
        }

        // 不可访问期间同 inode 改写为同大小内容并恢复 mtime；移回后仅 ctime 与内容变化。
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&hidden, "bravo\n").unwrap();
        std::fs::OpenOptions::new()
            .write(true)
            .open(&hidden)
            .unwrap()
            .set_modified(old_mtime)
            .unwrap();
        std::fs::rename(&hidden, &path).unwrap();

        let (_, recovered) = host
            .execute(
                "watch-recovered-after-rewrite",
                None,
                RpcCommand::CheckFileWatch { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        match recovered {
            RpcResult::FileWatch { status } => {
                assert_eq!(status.state, WatchState::Ready);
                assert_eq!(
                    status.change, "rewrite",
                    "恢复后同大小同 mtime 但内容变化必须按 rewrite 刷新而非快速返回旧内容"
                );
            }
            other => panic!("unexpected watch result: {other:?}"),
        }
        let (_, rows) = host
            .execute(
                "read-after-unavailable-rewrite",
                None,
                RpcCommand::ReadVisibleLines {
                    file_id: "f".into(),
                    start_line: 0,
                    count: 1,
                    session_id: None,
                    revision: None,
                },
                None,
            )
            .await
            .unwrap();
        match rows {
            RpcResult::VisibleLines { lines } => {
                assert_eq!(
                    lines.rows[0].as_ref().unwrap().content,
                    "bravo",
                    "从 unavailable 恢复时同大小同 mtime 改写必须重建内容"
                );
            }
            other => panic!("unexpected rows result: {other:?}"),
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn watch_detects_replacement_with_same_size_and_mtime() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.log");
        std::fs::write(&path, "alpha\n").unwrap();
        open_via_host(&host, "f", path.to_str().unwrap()).await;
        let old_mtime = std::fs::metadata(&path).unwrap().modified().unwrap();

        // 替换为同大小、同 mtime 的新 inode 文件
        let replacement = dir.path().join("replacement.log");
        std::fs::write(&replacement, "bravo\n").unwrap();
        std::fs::OpenOptions::new()
            .write(true)
            .open(&replacement)
            .unwrap()
            .set_modified(old_mtime)
            .unwrap();
        std::fs::rename(&replacement, &path).unwrap();
        let meta = std::fs::metadata(&path).unwrap();
        assert_eq!(meta.len(), 6);
        assert_eq!(meta.modified().unwrap(), old_mtime);

        host.execute(
            "watch-same-meta",
            None,
            RpcCommand::CheckFileWatch { file_id: "f".into() },
            None,
        )
        .await
        .unwrap();
        let (_, rows) = host
            .execute(
                "read-after-replace",
                None,
                RpcCommand::ReadVisibleLines {
                    file_id: "f".into(),
                    start_line: 0,
                    count: 1,
                    session_id: None,
                    revision: None,
                },
                None,
            )
            .await
            .unwrap();
        match rows {
            RpcResult::VisibleLines { lines } => {
                assert_eq!(
                    lines.rows[0].as_ref().unwrap().content,
                    "bravo",
                    "同大小同 mtime 的替换必须按 replace 重读内容"
                );
            }
            other => panic!("unexpected rows result: {other:?}"),
        }
        let (_, info) = host
            .execute(
                "info-after-replace",
                None,
                RpcCommand::GetFileInfo { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        match info {
            RpcResult::FileInfo { file } => {
                let watch = file.watch.expect("file watch status");
                assert_eq!(watch.change, "replace");
            }
            other => panic!("unexpected info result: {other:?}"),
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn check_file_watch_small_larger_rewrite_is_rewrite_not_append() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("small.log");
        std::fs::write(&path, "alpha\n").unwrap();
        open_via_host(&host, "f", path.to_str().unwrap()).await;
        assert!(std::fs::metadata(&path).unwrap().len() < 65536);

        // 同 inode 重写为更大的不同内容：必须报告 rewrite 且不累计新增行数。
        std::fs::write(&path, "gamma\ndelta\nepsilon\n").unwrap();
        let (_, watched) = host
            .execute(
                "watch-small-rewrite",
                None,
                RpcCommand::CheckFileWatch { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        match watched {
            RpcResult::FileWatch { status } => {
                assert_eq!(status.state, WatchState::Ready);
                assert_eq!(
                    status.change, "rewrite",
                    "小文件同 inode 重写为更大内容不得误报 append"
                );
                assert_eq!(status.appended_total, 0);
            }
            other => panic!("unexpected watch result: {other:?}"),
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn watch_detects_same_size_inplace_rewrite_with_restored_mtime() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.log");
        std::fs::write(&path, "alpha\n").unwrap();
        open_via_host(&host, "f", path.to_str().unwrap()).await;
        let old_mtime = std::fs::metadata(&path).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));

        // 同 inode 原地改写为同大小内容，并恢复原 mtime：只有 ctime 必然变化。
        std::fs::write(&path, "bravo\n").unwrap();
        std::fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(old_mtime)
            .unwrap();
        let meta = std::fs::metadata(&path).unwrap();
        assert_eq!(meta.len(), 6);
        assert_eq!(meta.modified().unwrap(), old_mtime);

        let (_, watched) = host
            .execute(
                "watch-same-meta-rewrite",
                None,
                RpcCommand::CheckFileWatch { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        match watched {
            RpcResult::FileWatch { status } => {
                assert_eq!(status.state, WatchState::Ready);
                assert_eq!(status.change, "rewrite");
            }
            other => panic!("unexpected watch result: {other:?}"),
        }
        let (_, rows) = host
            .execute(
                "read-after-rewrite",
                None,
                RpcCommand::ReadVisibleLines {
                    file_id: "f".into(),
                    start_line: 0,
                    count: 1,
                    session_id: None,
                    revision: None,
                },
                None,
            )
            .await
            .unwrap();
        match rows {
            RpcResult::VisibleLines { lines } => {
                assert_eq!(
                    lines.rows[0].as_ref().unwrap().content,
                    "bravo",
                    "同大小同 mtime 原地改写必须按 ctime 变化重建内容"
                );
            }
            other => panic!("unexpected rows result: {other:?}"),
        }
    }

    #[tokio::test]
    async fn corrupt_gzip_open_fails_without_residual_resources() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let workspace_dir = tempfile::tempdir().unwrap();
        let bad = workspace_dir.path().join("bad.log.gz");
        std::fs::write(&bad, b"not-a-gzip").unwrap();
        let before = host.snapshot().await.unwrap();
        let error = host
            .execute(
                "bad-gz",
                None,
                RpcCommand::OpenFile {
                    file_id: "gz".into(),
                    path: bad.to_string_lossy().to_string(),
                    encoding: None,
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(error.code, RpcErrorCode::InvalidInput);
        let after = host.snapshot().await.unwrap();
        assert_eq!(after.workspace_revision, before.workspace_revision);
        assert!(after.open_files.is_empty());
        let decompressed_dir = workspace_dir.path().join(".loglayer").join("decompressed");
        if decompressed_dir.exists() {
            let leftovers: Vec<_> = std::fs::read_dir(&decompressed_dir)
                .unwrap()
                .filter_map(|e| e.ok())
                .collect();
            assert!(leftovers.is_empty(), "解压失败不应残留文件: {leftovers:?}");
        }
        assert!(
            !workspace_dir.path().join(".loglayer").exists(),
            "解压失败不得留下空 .loglayer 目录"
        );
    }

    #[tokio::test]
    async fn gzip_open_rebuilds_cache_after_same_size_same_mtime_content_change() {
        use std::io::Write as _;
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let workspace_dir = tempfile::tempdir().unwrap();
        let gz_path = workspace_dir.path().join("app.log.gz");
        let encode = |content: &[u8]| {
            let mut encoder =
                flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::none());
            encoder.write_all(content).unwrap();
            encoder.finish().unwrap()
        };
        let first = encode(b"first line\n");
        let second = encode(b"other line\n");
        assert_eq!(first.len(), second.len());
        std::fs::write(&gz_path, &first).unwrap();
        let original_mtime = std::fs::metadata(&gz_path).unwrap().modified().unwrap();

        open_via_host(&host, "gz1", gz_path.to_str().unwrap()).await;
        let (_, rows) = host
            .execute(
                "gz-read-first",
                None,
                RpcCommand::ReadVisibleLines {
                    file_id: "gz1".into(),
                    start_line: 0,
                    count: 1,
                    session_id: None,
                    revision: None,
                },
                None,
            )
            .await
            .unwrap();
        match rows {
            RpcResult::VisibleLines { lines } => {
                assert_eq!(lines.rows[0].as_ref().unwrap().content, "first line");
            }
            other => panic!("unexpected rows result: {other:?}"),
        }

        // 同大小内容重新压缩并恢复 mtime：重新打开必须读取新内容，不得复用旧解压缓存。
        std::fs::write(&gz_path, &second).unwrap();
        std::fs::OpenOptions::new()
            .write(true)
            .open(&gz_path)
            .unwrap()
            .set_modified(original_mtime)
            .unwrap();
        let meta = std::fs::metadata(&gz_path).unwrap();
        assert_eq!(meta.len(), first.len() as u64);
        assert_eq!(meta.modified().unwrap(), original_mtime);

        open_via_host(&host, "gz2", gz_path.to_str().unwrap()).await;
        let (_, rows) = host
            .execute(
                "gz-read-second",
                None,
                RpcCommand::ReadVisibleLines {
                    file_id: "gz2".into(),
                    start_line: 0,
                    count: 1,
                    session_id: None,
                    revision: None,
                },
                None,
            )
            .await
            .unwrap();
        match rows {
            RpcResult::VisibleLines { lines } => {
                assert_eq!(
                    lines.rows[0].as_ref().unwrap().content,
                    "other line",
                    "同大小同 mtime 的 gzip 内容变化必须使解压缓存失效"
                );
            }
            other => panic!("unexpected rows result: {other:?}"),
        }
    }

    #[tokio::test]
    async fn valid_gzip_failing_validation_or_encoding_cleans_decompressed_cache() {
        use std::io::Write as _;
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let workspace_dir = tempfile::tempdir().unwrap();
        let decompressed_dir = workspace_dir.path().join(".loglayer").join("decompressed");

        let invalid_gz = workspace_dir.path().join("invalid-content.log.gz");
        let mut encoder =
            flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(b"ERROR line\nbad\x00nul\n").unwrap();
        std::fs::write(&invalid_gz, encoder.finish().unwrap()).unwrap();
        let error = host
            .execute(
                "gz-invalid-content",
                None,
                RpcCommand::OpenFile {
                    file_id: "gz-invalid".into(),
                    path: invalid_gz.to_string_lossy().to_string(),
                    encoding: None,
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(error.code, RpcErrorCode::InvalidTextFile, "NUL 内容应判非法日志: {error:?}");
        if decompressed_dir.exists() {
            let leftovers: Vec<_> = std::fs::read_dir(&decompressed_dir)
                .unwrap()
                .filter_map(|e| e.ok())
                .collect();
            assert!(
                leftovers.is_empty(),
                "校验失败不应残留解压缓存: {leftovers:?}"
            );
        }

        let valid_gz = workspace_dir.path().join("valid-content.log.gz");
        let mut encoder =
            flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(b"INFO ok\n").unwrap();
        std::fs::write(&valid_gz, encoder.finish().unwrap()).unwrap();
        let error = host
            .execute(
                "gz-bad-encoding",
                None,
                RpcCommand::OpenFile {
                    file_id: "gz-encoding".into(),
                    path: valid_gz.to_string_lossy().to_string(),
                    encoding: Some("definitely-not-an-encoding".into()),
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(error.code, RpcErrorCode::InvalidInput, "未知编码应返回输入错误: {error:?}");
        if decompressed_dir.exists() {
            let leftovers: Vec<_> = std::fs::read_dir(&decompressed_dir)
                .unwrap()
                .filter_map(|e| e.ok())
                .collect();
            assert!(
                leftovers.is_empty(),
                "编码校验失败不应残留解压缓存: {leftovers:?}"
            );
        }
        assert!(
            !workspace_dir.path().join(".loglayer").exists(),
            "校验/编码失败不得留下空 .loglayer 目录"
        );
        assert!(host.snapshot().await.unwrap().open_files.is_empty());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn open_gzip_replaces_preplanted_symlink_cache_entry() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let workspace = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let gz_path = workspace.path().join("app.log.gz");
        let mut encoder =
            flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        std::io::Write::write_all(&mut encoder, b"alpha\nbeta\n").unwrap();
        std::fs::write(&gz_path, encoder.finish().unwrap()).unwrap();

        let cache_entry =
            loglayer_core::compressed::materialize_gzip(&gz_path, Some(workspace.path())).unwrap();
        std::fs::remove_file(&cache_entry).unwrap();
        let secret = outside.path().join("secret.txt");
        std::fs::write(&secret, b"TOP SECRET\n").unwrap();
        std::os::unix::fs::symlink(&secret, &cache_entry).unwrap();

        let (_, opened) = host
            .execute(
                "open-gz-leaf-symlink",
                None,
                RpcCommand::OpenFile {
                    file_id: "f".into(),
                    path: gz_path.to_string_lossy().to_string(),
                    encoding: None,
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(opened, RpcResult::FileInfo { .. }));
        let (_, lines) = host
            .execute(
                "read-gz-leaf-symlink",
                None,
                RpcCommand::ReadVisibleLines {
                    file_id: "f".into(),
                    start_line: 0,
                    count: 2,
                    session_id: None,
                    revision: None,
                },
                None,
            )
            .await
            .unwrap();
        let RpcResult::VisibleLines { lines } = lines else {
            panic!("unexpected lines result");
        };
        let contents: Vec<&str> = lines
            .rows
            .iter()
            .filter_map(|row| row.as_ref().map(|line| line.content.as_str()))
            .collect();
        assert_eq!(contents, vec!["alpha", "beta"]);
        assert_eq!(std::fs::read(&secret).unwrap(), b"TOP SECRET\n");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn workspace_loglayer_symlink_gzip_falls_back_and_persist_is_rejected() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let workspace = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), workspace.path().join(".loglayer"))
            .unwrap();
        let gz_path = workspace.path().join("app.log.gz");
        let mut encoder =
            flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        std::io::Write::write_all(&mut encoder, b"alpha\nbeta\n").unwrap();
        std::fs::write(&gz_path, encoder.finish().unwrap()).unwrap();

        let (_, opened) = host
            .execute(
                "open-gz-symlink",
                None,
                RpcCommand::OpenFile {
                    file_id: "f".into(),
                    path: gz_path.to_string_lossy().to_string(),
                    encoding: None,
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(opened, RpcResult::FileInfo { .. }));

        let (_, lines) = host
            .execute(
                "read-gz-symlink",
                None,
                RpcCommand::ReadVisibleLines {
                    file_id: "f".into(),
                    start_line: 0,
                    count: 2,
                    session_id: None,
                    revision: None,
                },
                None,
            )
            .await
            .unwrap();
        let RpcResult::VisibleLines { lines } = lines else {
            panic!("unexpected lines result");
        };
        let contents: Vec<&str> = lines
            .rows
            .iter()
            .filter_map(|row| row.as_ref().map(|line| line.content.as_str()))
            .collect();
        assert_eq!(contents, vec!["alpha", "beta"]);

        let persisted = host
            .execute(
                "put-symlink-workspace",
                None,
                RpcCommand::PutWorkspaceState {
                    folder_path: Some(workspace.path().to_string_lossy().to_string()),
                    key: "layout".into(),
                    value: "x".into(),
                },
                None,
            )
            .await;
        assert!(
            matches!(
                persisted,
                Err(_) | Ok((_, RpcResult::Ack { ok: false }))
            ),
            "符号链接 .loglayer 下工作区持久化必须失败: {persisted:?}"
        );
        assert_eq!(
            std::fs::read_dir(outside.path()).unwrap().count(),
            0,
            "符号链接 .loglayer 目标不得被写入 gzip 缓存或工作区文档"
        );
        let derived = state
            .get_session("f")
            .unwrap()
            .lock()
            .unwrap()
            .source
            .path
            .clone();
        host.execute(
            "close-gz-symlink",
            None,
            RpcCommand::CloseFile { file_id: "f".into() },
            None,
        )
        .await
        .unwrap();
        let _ = std::fs::remove_file(derived);
    }

    async fn diagnostics_via_host(host: &Arc<WorkspaceHost>) -> DiagnosticsReport {
        let (_, result) = host
            .execute("diag", None, RpcCommand::GetDiagnostics, None)
            .await
            .unwrap();
        match result {
            RpcResult::Diagnostics { report } => report,
            other => panic!("unexpected result: {other:?}"),
        }
    }

    #[tokio::test]
    async fn disabled_ancestor_folder_filter_excluded_from_plan_and_watch() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file = temp_log("ERROR one\nINFO two\n");
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;

        let folder = loglayer_protocol::LayerDto {
            id: "outer".into(),
            kind: "FOLDER".into(),
            name: "外层分组".into(),
            enabled: false,
            is_locked: None,
            is_collapsed: Some(false),
            is_system_managed: None,
            group_id: None,
            config: BTreeMap::new(),
        };
        let child = loglayer_protocol::LayerDto {
            id: "child".into(),
            kind: "FILTER".into(),
            name: "错误过滤".into(),
            enabled: true,
            is_locked: None,
            is_collapsed: None,
            is_system_managed: None,
            group_id: Some("outer".into()),
            config: BTreeMap::from([("query".to_string(), json!("ERROR"))]),
        };
        host.execute(
            "dirty-view",
            None,
            view_layers(vec![folder, child.clone()], None),
            None,
        )
        .await
        .unwrap();
        let after_view = host.snapshot().await.unwrap();
        assert_eq!(
            after_view.open_files[0].visible_len, 2,
            "祖先文件夹禁用时子过滤层不得生效"
        );

        // watch 追加后仍按规范化后的有效图层重算（不因脏数据重新启用子层）
        std::fs::OpenOptions::new()
            .append(true)
            .open(file.path())
            .unwrap()
            .write_all(b"INFO three\n")
            .unwrap();
        host.execute(
            "dirty-watch",
            None,
            RpcCommand::CheckFileWatch { file_id: "f".into() },
            None,
        )
        .await
        .unwrap();
        let after_watch = host.snapshot().await.unwrap();
        assert_eq!(after_watch.open_files[0].visible_len, 3);
        let (_, rows) = host
            .execute(
                "dirty-read",
                None,
                RpcCommand::ReadVisibleLines {
                    file_id: "f".into(),
                    start_line: 0,
                    count: 3,
                    session_id: None,
                    revision: None,
                },
                None,
            )
            .await
            .unwrap();
        match rows {
            RpcResult::VisibleLines { lines } => {
                let contents: Vec<String> = lines
                    .rows
                    .into_iter()
                    .filter_map(|row| row.map(|row| row.content))
                    .collect();
                assert_eq!(contents, vec!["ERROR one", "INFO two", "INFO three"]);
            }
            other => panic!("unexpected rows: {other:?}"),
        }
    }

    #[tokio::test]
    async fn plan_cache_reuses_result_across_render_layer_changes() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file = temp_log("alpha one\nbeta two\nalpha three\n");
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;

        let filter = layer_filter("alpha");
        let highlight = loglayer_protocol::LayerDto {
            id: "hl".into(),
            kind: "HIGHLIGHT".into(),
            name: "高亮".into(),
            enabled: true,
            is_locked: None,
            is_collapsed: None,
            is_system_managed: None,
            group_id: None,
            config: BTreeMap::from([
                ("query".to_string(), json!("alpha")),
                ("color".to_string(), json!("#ef4444")),
                ("opacity".to_string(), json!(100)),
            ]),
        };
        host.execute(
            "view-render-1",
            None,
            view_layers(vec![filter.clone(), highlight.clone()], None),
            None,
        )
        .await
        .unwrap();
        let first = diagnostics_via_host(&host).await;
        assert_eq!(first.cache_stats["pipeline"].computed, 1);
        assert_eq!(first.cache_stats["pipeline"].memory_hit, 0);

        // 仅修改渲染层（高亮词/颜色、行着色、JSON 字段高亮等）不改变可见性/匹配计划，
        // 必须复用计划缓存，同时新渲染配置必须作用于后续读取的行。
        let mut restyled = highlight;
        restyled.name = "高亮改名".into();
        restyled
            .config
            .insert("query".to_string(), json!("one"));
        restyled
            .config
            .insert("color".to_string(), json!("#00ff00"));
        let rowtint = loglayer_protocol::LayerDto {
            id: "rt".into(),
            kind: "ROWTINT".into(),
            name: "行着色".into(),
            enabled: true,
            is_locked: None,
            is_collapsed: None,
            is_system_managed: None,
            group_id: None,
            config: BTreeMap::from([
                ("query".to_string(), json!("three")),
                ("color".to_string(), json!("#ff0000")),
                ("opacity".to_string(), json!(30)),
            ]),
        };
        host.execute(
            "view-render-2",
            None,
            view_layers(vec![filter.clone(), restyled, rowtint], None),
            None,
        )
        .await
        .unwrap();
        let second = diagnostics_via_host(&host).await;
        assert_eq!(
            second.cache_stats["pipeline"].computed, 1,
            "仅渲染层配置变化不得导致计划重算"
        );
        assert_eq!(second.cache_stats["pipeline"].memory_hit, 1);

        let (_, rows) = host
            .execute(
                "read-restyled",
                None,
                RpcCommand::ReadVisibleLines {
                    file_id: "f".into(),
                    start_line: 0,
                    count: 2,
                    session_id: None,
                    revision: None,
                },
                None,
            )
            .await
            .unwrap();
        match rows {
            RpcResult::VisibleLines { lines } => {
                let first_row = lines.rows[0].as_ref().expect("row 0");
                assert!(
                    first_row
                        .segments
                        .iter()
                        .any(|segment| segment.style_token.contains("#00ff00")),
                    "缓存命中后仍须应用新的高亮配置: {:?}",
                    first_row.segments
                );
                let second_row = lines.rows[1].as_ref().expect("row 1");
                let background = second_row
                    .row_style
                    .as_ref()
                    .and_then(|style| style.background_token.as_deref())
                    .unwrap_or("");
                assert!(
                    background.contains("rowtint|#ff0000|30"),
                    "缓存命中后仍须应用新的行背景配置: {background}"
                );
            }
            other => panic!("unexpected lines: {other:?}"),
        }
    }

    #[tokio::test]
    async fn plan_cache_reuses_result_across_ui_metadata_changes() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file = temp_log("alpha one\nbeta two\nalpha three\n");
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;

        let base = layer_filter("alpha");
        host.execute("view-base", None, view_layers(vec![base.clone()], None), None)
            .await
            .unwrap();
        let first = diagnostics_via_host(&host).await;
        assert_eq!(first.cache_stats["pipeline"].computed, 1);
        assert_eq!(first.cache_stats["pipeline"].memory_hit, 0);

        // 仅修改 UI 元数据（名称/折叠/锁定/分组/系统托管标记/图层 id），功能配置不变：
        // 计划结果完全相同，必须命中同一缓存条目而不是整文件重算。
        let mut redecorated = base;
        redecorated.id = "renamed-layer-id".into();
        redecorated.name = "改名后的过滤图层".into();
        redecorated.is_collapsed = Some(true);
        redecorated.is_locked = Some(true);
        redecorated.group_id = Some("folder-1".into());
        redecorated.is_system_managed = Some(false);
        host.execute(
            "view-redecorated",
            None,
            view_layers(vec![redecorated], None),
            None,
        )
        .await
        .unwrap();
        let second = diagnostics_via_host(&host).await;
        assert_eq!(
            second.cache_stats["pipeline"].computed, 1,
            "仅 UI 元数据变化不得导致计划重算"
        );
        assert_eq!(
            second.cache_stats["pipeline"].memory_hit, 1,
            "功能等价的图层配置必须复用缓存结果"
        );
    }

    #[tokio::test]
    async fn diagnostics_records_stage_timings_and_result_sources() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file = temp_log("alpha one\nbeta two\nalpha three\n");
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;

        let report = diagnostics_via_host(&host).await;
        assert!(report
            .stage_timings
            .iter()
            .any(|timing| timing.stage == "index" && timing.file_id.as_deref() == Some("f")));
        assert!(report.cache_stats.contains_key("pipeline"));
        assert!(report.cache_stats.contains_key("search"));

        // 首次过滤 => 原生重算；相同视图再次同步 => 内存结果复用
        let command = view_layers(vec![layer_filter("alpha")], None);
        host.execute("view-1", None, command.clone(), None)
            .await
            .unwrap();
        let after_first = diagnostics_via_host(&host).await;
        assert_eq!(after_first.cache_stats["pipeline"].computed, 1);
        assert_eq!(after_first.cache_stats["pipeline"].memory_hit, 0);
        host.execute("view-2", None, command, None)
            .await
            .unwrap();
        let after_second = diagnostics_via_host(&host).await;
        assert_eq!(after_second.cache_stats["pipeline"].computed, 1);
        assert_eq!(after_second.cache_stats["pipeline"].memory_hit, 1);
        assert!(after_second
            .stage_timings
            .iter()
            .any(|timing| timing.stage == "filter" && timing.file_id.as_deref() == Some("f")));

        // 搜索视图同样分别记录 search 来源与耗时
        let search_cmd = RpcCommand::ApplyView {
            file_id: "f".into(),
            layers: Vec::new(),
            search: Some(SearchConfigDto {
                query: "alpha".into(),
                regex: false,
                case_sensitive: false,
                whole_word: false,
                mode: SearchMode::Highlight,
                include_hidden: false,
            }),
        };
        host.execute("search-1", None, search_cmd.clone(), None)
            .await
            .unwrap();
        host.execute("search-2", None, search_cmd, None)
            .await
            .unwrap();
        let after_search = diagnostics_via_host(&host).await;
        assert_eq!(after_search.cache_stats["search"].computed, 1);
        assert_eq!(after_search.cache_stats["search"].memory_hit, 1);
        assert!(after_search
            .stage_timings
            .iter()
            .any(|timing| timing.stage == "search"));

        // 可见行取行 => render 阶段；导出 => export 阶段
        host.execute(
            "read-window",
            None,
            RpcCommand::ReadVisibleLines {
                file_id: "f".into(),
                start_line: 0,
                count: 2,
                session_id: None,
                revision: None,
            },
            None,
        )
        .await
        .unwrap();
        host.execute(
            "export",
            None,
            RpcCommand::ExportVisibleContent {
                file_id: "f".into(),
                format: ProtoExportFormat::Txt,
                include_line_numbers: true,
            },
            None,
        )
        .await
        .unwrap();
        let final_report = diagnostics_via_host(&host).await;
        for stage in ["render", "export"] {
            assert!(
                final_report
                    .stage_timings
                    .iter()
                    .any(|timing| timing.stage == stage && timing.file_id.as_deref() == Some("f")),
                "missing stage {stage}: {:?}",
                final_report.stage_timings
            );
        }
        assert!(final_report.stage_timings.len() <= 128);
        let json = serde_json::to_value(&final_report).unwrap();
        assert!(json.get("workspaceRevision").is_some());
        assert!(json["cacheStats"]["pipeline"].get("memoryHit").is_some());
        assert!(json["cacheStats"]["pipeline"].get("computed").is_some());
    }

    async fn bookmarks_via_host(host: &Arc<WorkspaceHost>) -> Vec<loglayer_protocol::BookmarkEntry> {
        let (_, result) = host
            .execute(
                "get-bookmarks",
                None,
                RpcCommand::GetBookmarks { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        match result {
            RpcResult::Bookmarks { bookmarks } => bookmarks,
            other => panic!("unexpected result: {other:?}"),
        }
    }

    #[tokio::test]
    async fn apply_view_and_decorations_refresh_precompiled_render_and_transform_plans() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let file = temp_log("ERROR payload\nINFO payload\n");
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;
        let highlight = |color: &str| loglayer_protocol::LayerDto {
            id: "hl".into(),
            kind: "HIGHLIGHT".into(),
            name: "hl".into(),
            enabled: true,
            is_locked: None,
            is_collapsed: None,
            is_system_managed: None,
            group_id: None,
            config: BTreeMap::from([
                ("query".to_string(), json!("ERROR")),
                ("color".to_string(), json!(color)),
            ]),
        };
        let replace = loglayer_protocol::LayerDto {
            id: "rp".into(),
            kind: "REPLACE".into(),
            name: "rp".into(),
            enabled: true,
            is_locked: None,
            is_collapsed: None,
            is_system_managed: None,
            group_id: None,
            config: BTreeMap::from([
                ("find".to_string(), json!("payload")),
                ("replace".to_string(), json!("data")),
            ]),
        };
        host.execute("apply-color", None, view_layers(vec![highlight("#ff0000")], None), None)
            .await
            .unwrap();
        let read = || {
            host.execute(
                "read",
                None,
                RpcCommand::ReadVisibleLines {
                    file_id: "f".into(),
                    start_line: 0,
                    count: 2,
                    session_id: None,
                    revision: None,
                },
                None,
            )
        };
        let (_, result) = read().await.unwrap();
        let RpcResult::VisibleLines { lines } = result else { panic!("unexpected result") };
        let row = lines.rows[0].as_ref().unwrap();
        assert_eq!(row.content, "ERROR payload");
        assert_eq!(row.segments[0].style_token, "highlight|#ff0000|100|0");

        host.execute(
            "decorate",
            None,
            RpcCommand::SetDecorations {
                file_id: "f".into(),
                layers: vec![highlight("#00ff00"), replace],
            },
            None,
        )
        .await
        .unwrap();
        let (_, result) = read().await.unwrap();
        let RpcResult::VisibleLines { lines } = result else { panic!("unexpected result") };
        let row = lines.rows[0].as_ref().unwrap();
        assert_eq!(row.content, "ERROR data");
        assert_eq!(row.segments[0].style_token, "highlight|#00ff00|100|0");

        let (_, preview) = host
            .execute(
                "indices",
                None,
                RpcCommand::GetLinesByIndices {
                    file_id: "f".into(),
                    indices: vec![0, 1],
                },
                None,
            )
            .await
            .unwrap();
        let RpcResult::LinesByIndices { rows } = preview else { panic!("unexpected result") };
        assert_eq!(rows[0].text, "ERROR data");
        assert_eq!(rows[1].text, "INFO data");
    }

    #[tokio::test]
    async fn read_visible_lines_returns_engine_style_tokens_for_visible_rows() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let file = temp_log("ERROR alpha\nINFO beta\nERROR gamma\n");
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;
        let layers = vec![
            loglayer_protocol::LayerDto {
                id: "hl".into(),
                kind: "HIGHLIGHT".into(),
                name: "hl".into(),
                enabled: true,
                is_locked: None,
                is_collapsed: None,
                is_system_managed: None,
                group_id: None,
                config: BTreeMap::from([
                    ("query".to_string(), json!("ERROR")),
                    ("color".to_string(), json!("#ff0000")),
                ]),
            },
            loglayer_protocol::LayerDto {
                id: "rt".into(),
                kind: "ROWTINT".into(),
                name: "rt".into(),
                enabled: true,
                is_locked: None,
                is_collapsed: None,
                is_system_managed: None,
                group_id: None,
                config: BTreeMap::from([
                    ("query".to_string(), json!("beta")),
                    ("color".to_string(), json!("#00ff00")),
                    ("opacity".to_string(), json!(50)),
                ]),
            },
        ];
        host.execute("apply", None, view_layers(layers, None), None)
            .await
            .unwrap();
        let (_, result) = host
            .execute(
                "read",
                None,
                RpcCommand::ReadVisibleLines {
                    file_id: "f".into(),
                    start_line: 0,
                    count: 3,
                    session_id: None,
                    revision: None,
                },
                None,
            )
            .await
            .unwrap();
        let RpcResult::VisibleLines { lines } = result else {
            panic!("unexpected result");
        };
        let row = lines.rows[0].as_ref().unwrap();
        assert_eq!(row.index, 0);
        assert_eq!(row.segments.len(), 1);
        assert_eq!(row.segments[0].start, 0);
        assert_eq!(row.segments[0].end, 5);
        assert_eq!(row.segments[0].style_token, "highlight|#ff0000|100|0");
        let row2 = lines.rows[1].as_ref().unwrap();
        assert!(row2.segments.is_empty());
        assert_eq!(
            row2.row_style
                .as_ref()
                .and_then(|style| style.background_token.as_deref()),
            Some("rowtint|#00ff00|50")
        );
    }

    #[tokio::test]
    async fn worker_config_roundtrip_maps_to_engine_parallel_budget() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let (_, ack) = host
            .execute(
                "set-workers",
                None,
                RpcCommand::SetWorkerConfig { max_workers: 2 },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(ack, RpcResult::Ack { ok: true }));
        let (_, result) = host
            .execute("get-workers", None, RpcCommand::GetWorkerConfig, None)
            .await
            .unwrap();
        match result {
            RpcResult::WorkerConfig { config } => {
                assert_eq!(config.max_workers, 2);
                assert!(config.cpu_count >= 1);
            }
            other => panic!("unexpected result: {other:?}"),
        }
        assert_eq!(loglayer_core::parallel::current_worker_limit(), 2);
        // 恢复默认并行度，避免影响同进程其他测试的资源预期
        let _ = loglayer_core::parallel::configure_worker_limit(4);
    }

    #[tokio::test]
    async fn bookmark_anchors_relocate_survive_append_and_mark_dangling_on_replace() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file = temp_log("alpha\nneedle line\nomega\n");
        let path = file.path().to_string_lossy().to_string();
        open_via_host(&host, "f", &path).await;
        host.execute(
            "toggle",
            None,
            RpcCommand::ToggleBookmark {
                file_id: "f".into(),
                line_index: 1,
            },
            None,
        )
        .await
        .unwrap();
        let entries = bookmarks_via_host(&host).await;
        assert_eq!(entries.len(), 1);
        let anchor = entries[0].anchor.as_ref().expect("bookmark must carry content anchor");
        assert_eq!(entries[0].line_index, 1);
        assert_eq!(anchor.quote, "needle line");
        assert!(!anchor.dangling);
        assert_eq!(anchor.source_id.0, entries[0].anchor.as_ref().unwrap().source_id.0);
        assert!(!anchor.quote_hash.is_empty());
        assert!(anchor.byte_end > anchor.byte_start);
        // 锚点/书签 DTO 序列化不泄漏宿主绝对路径
        let serialized = serde_json::to_string(&entries).unwrap();
        assert!(!serialized.contains(&path), "anchor must not leak path: {serialized}");

        // 末尾追加：原书签仍精确指向原内容
        std::fs::OpenOptions::new()
            .append(true)
            .open(file.path())
            .unwrap()
            .write_all(b"appended tail\n")
            .unwrap();
        host.execute(
            "watch-append",
            None,
            RpcCommand::CheckFileWatch { file_id: "f".into() },
            None,
        )
        .await
        .unwrap();
        let after_append = bookmarks_via_host(&host).await;
        let anchor_after = after_append[0].anchor.as_ref().unwrap();
        assert!(!anchor_after.dangling);
        assert_eq!(anchor_after.quote, "needle line");
        assert_eq!(after_append[0].line_index, 1);

        // 替换原内容：引文不匹配 => 悬空但保留原记录/引文/哈希与注释数据
        // Windows 上已映射文件不能被截断改写（ERROR_USER_MAPPED_FILE），原地替换仅 Unix 验证。
        #[cfg(unix)]
        {
            std::fs::write(file.path(), "alpha\ncompletely different\nomega\n").unwrap();
            host.execute(
                "watch-replace",
                None,
                RpcCommand::CheckFileWatch { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
            let after_replace = bookmarks_via_host(&host).await;
            let dangling_anchor = after_replace[0].anchor.as_ref().unwrap();
            assert!(
                dangling_anchor.dangling,
                "replaced content must mark bookmark dangling"
            );
            assert_eq!(dangling_anchor.quote, "needle line");
            assert_eq!(dangling_anchor.quote_hash, anchor.quote_hash);
            assert_eq!(after_replace[0].line_index, 1);
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn relocated_bookmark_actions_target_resolved_line() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.log");
        std::fs::write(&path, "alpha\nneedle line\nomega\n").unwrap();
        open_via_host(&host, "f", path.to_str().unwrap()).await;
        host.execute(
            "bm-toggle",
            None,
            RpcCommand::ToggleBookmark {
                file_id: "f".into(),
                line_index: 1,
            },
            None,
        )
        .await
        .unwrap();
        // 文件头插入一行后书签锚点重定位到新物理行 2
        std::fs::write(&path, "header\nalpha\nneedle line\nomega\n").unwrap();
        host.execute(
            "bm-watch",
            None,
            RpcCommand::CheckFileWatch { file_id: "f".into() },
            None,
        )
        .await
        .unwrap();
        let relocated = bookmarks_via_host(&host).await;
        assert_eq!(relocated.len(), 1);
        assert_eq!(relocated[0].line_index, 2);
        assert!(!relocated[0].anchor.as_ref().unwrap().dangling);

        let (_, updated) = host
            .execute(
                "bm-comment",
                None,
                RpcCommand::UpdateBookmarkComment {
                    file_id: "f".into(),
                    line_index: 2,
                    comment: "note".into(),
                },
                None,
            )
            .await
            .unwrap();
        match updated {
            RpcResult::Bookmarks { bookmarks } => {
                assert_eq!(bookmarks.len(), 1, "重定位书签更新注释不得新增重复项");
                assert_eq!(bookmarks[0].line_index, 2);
                assert_eq!(bookmarks[0].comment, "note");
            }
            other => panic!("unexpected bookmark update result: {other:?}"),
        }

        let (_, toggled) = host
            .execute(
                "bm-toggle-resolved",
                None,
                RpcCommand::ToggleBookmark {
                    file_id: "f".into(),
                    line_index: 2,
                },
                None,
            )
            .await
            .unwrap();
        match toggled {
            RpcResult::Bookmarks { bookmarks } => {
                assert!(bookmarks.is_empty(), "重定位书签应被移除: {bookmarks:?}");
            }
            other => panic!("unexpected bookmark toggle result: {other:?}"),
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn empty_line_bookmark_relocates_after_head_insert() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.log");
        std::fs::write(&path, "alpha\n\nomega\n").unwrap();
        open_via_host(&host, "f", path.to_str().unwrap()).await;
        host.execute(
            "bm-empty-toggle",
            None,
            RpcCommand::ToggleBookmark {
                file_id: "f".into(),
                line_index: 1,
            },
            None,
        )
        .await
        .unwrap();
        let before = bookmarks_via_host(&host).await;
        assert_eq!(before.len(), 1);
        assert_eq!(before[0].line_index, 1);
        assert_eq!(before[0].anchor.as_ref().unwrap().quote, "");

        std::fs::write(&path, "header\nalpha\n\nomega\n").unwrap();
        host.execute(
            "bm-empty-watch",
            None,
            RpcCommand::CheckFileWatch { file_id: "f".into() },
            None,
        )
        .await
        .unwrap();
        let after = bookmarks_via_host(&host).await;
        assert_eq!(after.len(), 1);
        assert_eq!(
            after[0].line_index, 2,
            "空行书签在文件头插入后应重定位到新的空行行号"
        );
        let anchor = after[0].anchor.as_ref().unwrap();
        assert!(!anchor.dangling, "空行仍存在时不应悬空: {anchor:?}");
        assert_eq!(anchor.quote, "");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn crlf_bookmark_anchor_relocates_after_line_ending_normalization() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.log");
        std::fs::write(&path, "alpha\r\nneedle line\r\n\r\nomega\r\n").unwrap();
        open_via_host(&host, "f", path.to_str().unwrap()).await;
        for (req, line_index) in [("bm-crlf-toggle", 1), ("bm-crlf-empty-toggle", 2)] {
            host.execute(
                req,
                None,
                RpcCommand::ToggleBookmark {
                    file_id: "f".into(),
                    line_index,
                },
                None,
            )
            .await
            .unwrap();
        }
        let before = bookmarks_via_host(&host).await;
        assert_eq!(before.len(), 2);
        assert_eq!(
            before[0].anchor.as_ref().unwrap().quote,
            "needle line",
            "CRLF 行锚点引文不应包含行尾 CR"
        );
        assert_eq!(before[1].anchor.as_ref().unwrap().quote, "");

        // 头部插入 CRLF 行
        std::fs::write(&path, "header\r\nalpha\r\nneedle line\r\n\r\nomega\r\n").unwrap();
        host.execute(
            "bm-crlf-insert",
            None,
            RpcCommand::CheckFileWatch { file_id: "f".into() },
            None,
        )
        .await
        .unwrap();
        let after_insert = bookmarks_via_host(&host).await;
        assert_eq!(after_insert.len(), 2);
        assert_eq!(after_insert[0].line_index, 2);
        assert_eq!(after_insert[1].line_index, 3);
        assert!(!after_insert[0].anchor.as_ref().unwrap().dangling);
        assert!(!after_insert[1].anchor.as_ref().unwrap().dangling);

        // 整体归一化为 LF 换行后书签仍指向原内容行且不悬空
        std::fs::write(&path, "header\nalpha\nneedle line\n\nomega\n").unwrap();
        host.execute(
            "bm-crlf-normalize",
            None,
            RpcCommand::CheckFileWatch { file_id: "f".into() },
            None,
        )
        .await
        .unwrap();
        let after_normalize = bookmarks_via_host(&host).await;
        assert_eq!(after_normalize.len(), 2);
        assert_eq!(after_normalize[0].line_index, 2);
        assert_eq!(after_normalize[1].line_index, 3);
        let anchor = after_normalize[0].anchor.as_ref().unwrap();
        assert!(!anchor.dangling, "换行符归一化后书签不应悬空: {anchor:?}");
        assert_eq!(anchor.quote, "needle line");
        let empty_anchor = after_normalize[1].anchor.as_ref().unwrap();
        assert!(!empty_anchor.dangling, "空行书签不应悬空: {empty_anchor:?}");
        assert_eq!(empty_anchor.quote, "");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn relocated_bookmark_old_key_actions_do_not_target_relocated_entry() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.log");
        std::fs::write(&path, "alpha\nneedle line\nomega\n").unwrap();
        open_via_host(&host, "f", path.to_str().unwrap()).await;
        host.execute(
            "bm-toggle",
            None,
            RpcCommand::ToggleBookmark {
                file_id: "f".into(),
                line_index: 1,
            },
            None,
        )
        .await
        .unwrap();
        std::fs::write(&path, "header\nalpha\nneedle line\nomega\n").unwrap();
        host.execute(
            "bm-watch",
            None,
            RpcCommand::CheckFileWatch { file_id: "f".into() },
            None,
        )
        .await
        .unwrap();
        let relocated = bookmarks_via_host(&host).await;
        assert_eq!(relocated.len(), 1);
        assert_eq!(relocated[0].line_index, 2);

        // 旧存储键行号 1 现在对应 alpha 行，没有书签：更新注释不得误改重定位到第 2 行的书签。
        host.execute(
            "bm-old-comment",
            None,
            RpcCommand::UpdateBookmarkComment {
                file_id: "f".into(),
                line_index: 1,
                comment: "wrong".into(),
            },
            None,
        )
        .await
        .unwrap();
        let after_comment = bookmarks_via_host(&host).await;
        assert_eq!(after_comment.len(), 1);
        assert_eq!(after_comment[0].line_index, 2);
        assert_eq!(
            after_comment[0].comment, "",
            "旧键行号更新注释不得作用到已重定位书签: {after_comment:?}"
        );

        // 在第 1 行（alpha）新增书签不得删除第 2 行已重定位书签，两者应共存。
        host.execute(
            "bm-old-toggle",
            None,
            RpcCommand::ToggleBookmark {
                file_id: "f".into(),
                line_index: 1,
            },
            None,
        )
        .await
        .unwrap();
        let after_toggle = bookmarks_via_host(&host).await;
        assert_eq!(after_toggle.len(), 2, "应在第 1 行新增书签并保留第 2 行书签: {after_toggle:?}");
        assert_eq!(after_toggle[0].line_index, 1);
        assert_eq!(after_toggle[0].comment, "");
        assert_eq!(after_toggle[1].line_index, 2);
        assert_eq!(after_toggle[1].comment, "");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn non_utf8_bookmark_anchor_relocates_after_head_insert_and_restart() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gbk.log");
        let gbk = loglayer_core::encoding::encoding_rs_for("gbk");
        let encode = |text: &str| gbk.encode(text).0.into_owned();
        let body = encode("2026-01-01 错误 第一行\n2026-01-01 警告 目标中文行\n2026-01-01 信息 末行\n");
        std::fs::write(&path, &body).unwrap();

        open_via_host(&host, "f", path.to_str().unwrap()).await;
        let (_, info) = host
            .execute(
                "info-gbk",
                None,
                RpcCommand::GetFileInfo { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        match info {
            RpcResult::FileInfo { file } => assert_eq!(file.encoding, "gbk"),
            other => panic!("unexpected info: {other:?}"),
        }
        host.execute(
            "bm-toggle-gbk",
            None,
            RpcCommand::ToggleBookmark {
                file_id: "f".into(),
                line_index: 1,
            },
            None,
        )
        .await
        .unwrap();
        let before = bookmarks_via_host(&host).await;
        assert_eq!(before.len(), 1);
        let before_anchor = before[0].anchor.as_ref().unwrap();
        assert!(
            before_anchor.quote_raw_hex.is_some(),
            "非 UTF-8 引文应持久化原始字节十六进制: {before_anchor:?}"
        );

        // 文件头插入一行（GBK）：书签锚点应按原始字节与上下文重定位到新物理行 2
        let mut combined = encode("2026-01-01 信息 头部插入\n");
        combined.extend_from_slice(&body);
        std::fs::write(&path, combined).unwrap();
        host.execute(
            "bm-watch-gbk",
            None,
            RpcCommand::CheckFileWatch { file_id: "f".into() },
            None,
        )
        .await
        .unwrap();
        let after = bookmarks_via_host(&host).await;
        assert_eq!(after.len(), 1);
        assert_eq!(
            after[0].line_index, 2,
            "GBK 日志文件头插入后书签应重定位到新行号"
        );
        let after_anchor = after[0].anchor.as_ref().unwrap();
        assert!(!after_anchor.dangling, "非 UTF-8 引文不应误判悬空");
        assert_eq!(after_anchor.quote_hash, before_anchor.quote_hash);

        // 重启宿主从工作区文档恢复锚点后仍能按原始字节重定位
        let restarted = Arc::new(AppState::new());
        let restarted_host = WorkspaceHost::spawn(restarted);
        open_via_host(&restarted_host, "f", path.to_str().unwrap()).await;
        let reloaded = bookmarks_via_host(&restarted_host).await;
        assert_eq!(reloaded.len(), 1);
        assert_eq!(reloaded[0].line_index, 2);
        assert!(!reloaded[0].anchor.as_ref().unwrap().dangling);
    }

    #[tokio::test]
    async fn bookmark_anchor_persists_without_paths_and_survives_restart() {
        let workspace = tempfile::tempdir().unwrap();
        let file_path = workspace.path().join("app.log");
        std::fs::write(&file_path, "alpha\nneedle line\nomega\n").unwrap();
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        open_via_host(&host, "f", file_path.to_str().unwrap()).await;
        host.execute(
            "toggle-persist",
            None,
            RpcCommand::ToggleBookmark {
                file_id: "f".into(),
                line_index: 1,
            },
            None,
        )
        .await
        .unwrap();
        let before = bookmarks_via_host(&host).await;
        let anchor_before = before[0].anchor.as_ref().unwrap().clone();

        // 重启宿主（新 AppState）重新打开同一文件，锚点从工作区文档恢复
        let restarted = Arc::new(AppState::new());
        let restarted_host = WorkspaceHost::spawn(restarted);
        open_via_host(&restarted_host, "f", file_path.to_str().unwrap()).await;
        let after = bookmarks_via_host(&restarted_host).await;
        assert_eq!(after.len(), 1);
        let anchor_after = after[0].anchor.as_ref().unwrap();
        assert_eq!(anchor_after.quote, "needle line");
        assert_eq!(anchor_after.quote_hash, anchor_before.quote_hash);
        assert_eq!(anchor_after.source_id.0, anchor_before.source_id.0);
        assert!(!anchor_after.dangling);

        let doc_text = std::fs::read_to_string(workspace.path().join(".loglayer/workspace.json"))
            .unwrap();
        assert!(!doc_text.contains(&file_path.to_string_lossy().to_string()));
        assert!(doc_text.contains("needle line"));
    }

    #[tokio::test]
    async fn diagnostics_snapshot_is_stable_during_concurrent_lifecycle_changes() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let file = temp_log("alpha\nbeta\ngamma\n");
        let path = file.path().to_str().unwrap().to_string();

        let mut workers = Vec::new();
        for worker in 0..4 {
            let host = host.clone();
            let path = path.clone();
            workers.push(tokio::spawn(async move {
                for cycle in 0..12 {
                    let file_id = format!("f{worker}");
                    let _ = host
                        .execute(
                            &format!("open-{worker}-{cycle}"),
                            None,
                            RpcCommand::OpenFile {
                                file_id: file_id.clone(),
                                path: path.clone(),
                                encoding: None,
                            },
                            None,
                        )
                        .await;
                    let _ = host
                        .execute(
                            &format!("view-{worker}-{cycle}"),
                            None,
                            RpcCommand::ApplyView {
                                file_id: file_id.clone(),
                                layers: vec![layer_filter("alpha")],
                                search: None,
                            },
                            None,
                        )
                        .await;
                    let _ = host
                        .execute(
                            &format!("close-{worker}-{cycle}"),
                            None,
                            RpcCommand::CloseFile {
                                file_id: file_id.clone(),
                            },
                            None,
                        )
                        .await;
                }
            }));
        }
        let diag_host = host.clone();
        let diagnostics = tokio::spawn(async move {
            let mut reports = Vec::new();
            for i in 0..80 {
                let (_, result) = diag_host
                    .execute(&format!("diag-{i}"), None, RpcCommand::GetDiagnostics, None)
                    .await
                    .expect("diagnostics must not fail during concurrent lifecycle changes");
                let RpcResult::Diagnostics { report } = result else {
                    panic!("unexpected diagnostics result");
                };
                serde_json::to_value(&report).expect("diagnostics must be serializable");
                assert!(report.stage_timings.len() <= 128);
                assert!(report.cache_stats.contains_key("pipeline"));
                assert!(report.cache_stats.contains_key("search"));
                for session in &report.sessions {
                    assert!(!session.session_id.is_empty());
                    assert!(!session.source_id.0.is_empty());
                    assert!(session.watch_state == WatchState::Ready || session.watch_state == WatchState::Unavailable);
                }
                reports.push(report);
            }
            reports
        });

        for worker in workers {
            worker.await.unwrap();
        }
        let reports = diagnostics.await.unwrap();
        assert_eq!(reports.len(), 80);
        // 结束态稳定可序列化
        let final_report = diagnostics_via_host(&host).await;
        assert!(final_report.sessions.is_empty());
    }

    #[tokio::test]
    async fn cancel_during_encoding_switch_does_not_commit() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let content = "2026-01-01 10:00:00 INFO line payload payload\n".repeat(180_000);
        let file = temp_log(&content);
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;
        {
            // 模拟编码切换开始时存在在途监视刷新（watch_state=updating 且持有监视令牌）。
            let session_arc = state.get_session("f").unwrap();
            let mut session = session_arc.lock().unwrap();
            session.watch_job_seq += 1;
            session.watch_state = WatchState::Updating;
            session.watch_cancel = Some(CancelToken::new());
            session.revision += 1;
            session.sequence += 1;
        }

        let token = CancelToken::new();
        let cancel_token = token.clone();
        let host_for_job = host.clone();
        let job = tokio::spawn(async move {
            host_for_job
                .execute(
                    "enc-cancel",
                    None,
                    RpcCommand::SetFileEncoding {
                        file_id: "f".into(),
                        encoding: "gbk".into(),
                    },
                    Some(cancel_token),
                )
                .await
        });
        // 等到编码任务已进入 dispatch 并登记活跃取消令牌，再取消该 RPC 请求
        let mut started = false;
        for _ in 0..2000 {
            if state
                .get_session("f")
                .map(|session| session.lock().unwrap().active_cancel.is_some())
                .unwrap_or(false)
            {
                started = true;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(1)).await;
        }
        assert!(started, "编码任务应已进入 dispatch");
        token.cancel();

        let result = job.await.unwrap();
        assert!(
            result.is_err(),
            "已取消的编码切换请求不得返回成功: {result:?}"
        );
        assert_eq!(
            result.unwrap_err().code,
            RpcErrorCode::Cancelled,
            "取消编码切换应返回 Cancelled 分类"
        );

        // 等待可能迟到的提交落定，会话编码必须保持原值
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        let snapshot = host.snapshot().await.unwrap();
        let opened = snapshot
            .open_files
            .iter()
            .find(|file| file.file_id == "f")
            .expect("file remains open");
        assert_eq!(
            opened.encoding, "utf-8",
            "取消的编码切换不得提交新编码/新源版本"
        );
        let session_arc = state.get_session("f").unwrap();
        let session = session_arc.lock().unwrap();
        assert!(
            session.active_cancel.is_none(),
            "取消的编码切换必须清理 active_cancel 令牌"
        );
        assert_eq!(
            session.watch_state,
            WatchState::Ready,
            "取消的编码切换必须恢复被抢占监视任务的 updating 状态"
        );
        assert!(
            session.watch_cancel.is_none(),
            "取消的编码切换不得遗留监视取消令牌"
        );
    }

    #[tokio::test]
    async fn failed_encoding_switch_settles_watch_state_and_job_token() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file = temp_log("alpha\nbeta\n");
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;
        {
            let session_arc = state.get_session("f").unwrap();
            let mut session = session_arc.lock().unwrap();
            session.watch_job_seq += 1;
            session.watch_state = WatchState::Updating;
            session.watch_cancel = Some(CancelToken::new());
            session.revision += 1;
            session.sequence += 1;
        }
        let mut events = state.rpc_events.subscribe();
        let error = host
            .execute(
                "enc-invalid",
                None,
                RpcCommand::SetFileEncoding {
                    file_id: "f".into(),
                    encoding: "definitely-not-an-encoding".into(),
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(error.code, RpcErrorCode::InvalidInput);

        let session_arc = state.get_session("f").unwrap();
        let session = session_arc.lock().unwrap();
        assert!(
            session.active_cancel.is_none(),
            "失败的编码切换必须清理 active_cancel 令牌"
        );
        assert_eq!(
            session.watch_state,
            WatchState::Ready,
            "失败的编码切换必须恢复被取消监视任务的 updating 状态"
        );
        assert!(
            session.watch_cancel.is_none(),
            "失败的编码切换不得遗留监视取消令牌"
        );
        drop(session);
        let (_, info) = host
            .execute(
                "enc-info",
                None,
                RpcCommand::GetFileInfo { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        match info {
            RpcResult::FileInfo { file } => {
                assert_eq!(file.watch.expect("watch status").state, WatchState::Ready)
            }
            other => panic!("unexpected info: {other:?}"),
        }
        let mut saw_ready = false;
        while let Ok(event) = events.try_recv() {
            if let loglayer_protocol::RpcEventKind::FileWatchUpdated { status } = event.event {
                if status.state == WatchState::Ready && status.file_id == "f" {
                    saw_ready = true;
                }
            }
        }
        assert!(saw_ready, "恢复 ready 必须广播 FileWatchUpdated 事件");
    }

    #[tokio::test]
    async fn successful_encoding_switch_publishes_watch_ready_after_preempting_refresh() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file = temp_log("alpha\nbeta\n");
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;
        {
            let session_arc = state.get_session("f").unwrap();
            let mut session = session_arc.lock().unwrap();
            session.watch_job_seq += 1;
            session.watch_state = WatchState::Updating;
            session.watch_cancel = Some(CancelToken::new());
            session.revision += 1;
            session.sequence += 1;
        }
        let mut events = state.rpc_events.subscribe();
        let (_, result) = host
            .execute(
                "enc-utf8",
                None,
                RpcCommand::SetFileEncoding {
                    file_id: "f".into(),
                    encoding: "utf-8".into(),
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(result, RpcResult::Ack { ok: true }));
        let session_arc = state.get_session("f").unwrap();
        let session = session_arc.lock().unwrap();
        assert_eq!(session.watch_state, WatchState::Ready);
        assert!(session.active_cancel.is_none());
        assert!(session.watch_cancel.is_none());
        drop(session);
        let mut saw_ready = false;
        while let Ok(event) = events.try_recv() {
            if let loglayer_protocol::RpcEventKind::FileWatchUpdated { status } = event.event {
                if status.state == WatchState::Ready && status.file_id == "f" {
                    saw_ready = true;
                }
            }
        }
        assert!(
            saw_ready,
            "编码切换提交恢复监视状态时必须广播 FileWatchUpdated ready 事件"
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn watch_commit_rejected_by_view_fence_restores_ready_and_clears_cancel() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file = temp_log("alpha\n");
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;
        std::fs::OpenOptions::new()
            .append(true)
            .open(file.path())
            .unwrap()
            .write_all(b"beta\n")
            .unwrap();
        let meta = watch::read_meta(file.path()).unwrap();
        let session_arc = state.get_session("f").unwrap();
        let snapshot = {
            let mut session = session_arc.lock().unwrap();
            session.watch_job_seq = 7;
            session.watch_state = WatchState::Updating;
            session.watch_cancel = Some(CancelToken::new());
            session.revision += 1;
            session.sequence += 1;
            watch::take_snapshot(&session)
        };
        let refresh =
            watch::compute_refresh(&snapshot, meta, 777, &CancelToken::new()).unwrap();

        // 监视刷新在途期间视图任务提交，推进 job_seq，使 CommitWatch 的栅栏失败。
        let (_, applied) = host
            .execute(
                "plan-bump",
                None,
                RpcCommand::ApplyView {
                    file_id: "f".into(),
                    layers: vec![],
                    search: None,
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(applied, RpcResult::Ack { ok: true }));

        let mut events = state.rpc_events.subscribe();
        let (reply_tx, reply_rx) = oneshot::channel();
        host.tx
            .send(HostMsg::CommitWatch {
                file_id: "f".into(),
                session_arc: session_arc.clone(),
                snapshot,
                refresh,
                meta,
                watch_job_seq: 7,
                reply: reply_tx,
            })
            .await
            .unwrap();
        let (_, result) = reply_rx.await.unwrap().unwrap();
        let status = match result {
            RpcResult::FileWatch { status } => status,
            other => panic!("unexpected watch reply: {other:?}"),
        };
        assert_eq!(
            status.state,
            WatchState::Ready,
            "栅栏拒绝的监视刷新不得让状态永久停留在 updating"
        );
        let session = session_arc.lock().unwrap();
        assert_eq!(session.watch_state, WatchState::Ready);
        assert!(
            session.watch_cancel.is_none(),
            "栅栏拒绝后必须清理监视取消令牌"
        );
        assert!(session.active_cancel.is_none());
        assert_eq!(
            session.source.line_count(),
            1,
            "栅栏拒绝的刷新结果不得写入旧源"
        );
        drop(session);
        let mut saw_ready = false;
        while let Ok(event) = events.try_recv() {
            if let loglayer_protocol::RpcEventKind::FileWatchUpdated { status } = event.event {
                if status.state == WatchState::Ready && status.file_id == "f" {
                    saw_ready = true;
                }
            }
        }
        assert!(saw_ready, "监视任务失败恢复必须广播 ready 事件");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn stale_watch_commit_cannot_override_unavailable_state() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.log");
        std::fs::write(&path, "alpha\n").unwrap();
        open_via_host(&host, "f", path.to_str().unwrap()).await;
        std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap()
            .write_all(b"beta\n")
            .unwrap();
        let meta = watch::read_meta(&path).unwrap();
        let session_arc = state.get_session("f").unwrap();
        let snapshot = {
            let mut session = session_arc.lock().unwrap();
            session.watch_job_seq = 7;
            session.watch_state = WatchState::Updating;
            session.watch_cancel = Some(CancelToken::new());
            session.revision += 1;
            session.sequence += 1;
            watch::take_snapshot(&session)
        };
        let refresh =
            watch::compute_refresh(&snapshot, meta, 888, &CancelToken::new()).unwrap();

        // 刷新在途期间文件被删除：不可访问状态必须使旧任务失效。
        std::fs::remove_file(&path).unwrap();
        let (_, unavailable) = host
            .execute(
                "watch-gone",
                None,
                RpcCommand::CheckFileWatch { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        match unavailable {
            RpcResult::FileWatch { status } => {
                assert_eq!(status.state, WatchState::Unavailable)
            }
            other => panic!("unexpected watch result: {other:?}"),
        }
        {
            let session = session_arc.lock().unwrap();
            assert!(
                session.watch_cancel.is_none(),
                "转为 unavailable 时必须清理在途监视任务令牌"
            );
        }

        let (reply_tx, reply_rx) = oneshot::channel();
        host.tx
            .send(HostMsg::CommitWatch {
                file_id: "f".into(),
                session_arc: session_arc.clone(),
                snapshot,
                refresh,
                meta,
                watch_job_seq: 7,
                reply: reply_tx,
            })
            .await
            .unwrap();
        let (_, result) = reply_rx.await.unwrap().unwrap();
        let status = match result {
            RpcResult::FileWatch { status } => status,
            other => panic!("unexpected watch reply: {other:?}"),
        };
        assert_eq!(
            status.state,
            WatchState::Unavailable,
            "文件不可访问后迟到的刷新结果不得把状态改回 ready"
        );
        let session = session_arc.lock().unwrap();
        assert_eq!(session.watch_state, WatchState::Unavailable);
        assert_eq!(
            session.source.line_count(),
            1,
            "失效的监视结果不得覆盖已有源内容"
        );
    }

    #[tokio::test]
    async fn failed_search_clears_active_cancel_token() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file = temp_log("alpha\nbeta\n");
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;
        let error = host
            .execute(
                "search-invalid",
                None,
                RpcCommand::Search {
                    file_id: "f".into(),
                    query: "[".into(),
                    regex: true,
                    case_sensitive: false,
                    whole_word: false,
                    mode: SearchMode::Highlight,
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(error.code, RpcErrorCode::InvalidInput);
        let session_arc = state.get_session("f").unwrap();
        let session = session_arc.lock().unwrap();
        assert!(
            session.active_cancel.is_none(),
            "失败的搜索/过滤任务不得残留 active_cancel 令牌"
        );
    }

    #[tokio::test]
    async fn immediate_reopen_after_close_discards_old_plan_result() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let mut content = String::new();
        for i in 0..180_000 {
            content.push_str(&format!("old line {i} ERROR\n"));
        }
        let file = temp_log(&content);
        let path = file.path().to_str().unwrap().to_string();
        open_via_host(&host, "f", &path).await;
        let mut events = host.state().rpc_events.subscribe();
        let host1 = host.clone();
        let processing = tokio::spawn(async move {
            host1
                .execute(
                    "req-old",
                    None,
                    view_layers(vec![layer_filter("ERROR")], None),
                    None,
                )
                .await
        });
        let mut started = false;
        while let Ok(event) = events.recv().await {
            if matches!(
                event.event,
                loglayer_protocol::RpcEventKind::OperationStarted { .. }
            ) {
                started = true;
                break;
            }
        }
        assert!(started);

        // 关闭后立即重开同一 fileId，旧任务尚未完成
        let close = host
            .execute(
                "req-close",
                None,
                RpcCommand::CloseFile { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(close.1, RpcResult::Ack { ok: true }));
        // Windows 上旧任务仍持有旧文件 mmap，不能截断改写原路径；用新文件在同一 fileId 下立即重开，验证旧任务结果同样被丢弃。
        let fresh = temp_log("fresh one\nfresh two\n");
        let fresh_path = fresh.path().to_string_lossy().to_string();
        open_via_host(&host, "f", &fresh_path).await;

        let old = processing.await.unwrap();
        assert!(old.is_err(), "旧会话迟到计划结果不得污染立即重开的新会话");
        assert!(matches!(
            old.unwrap_err().code,
            RpcErrorCode::Stale | RpcErrorCode::Cancelled
        ));

        let snapshot = host.snapshot().await.unwrap();
        assert_eq!(snapshot.open_files.len(), 1);
        assert_eq!(snapshot.open_files[0].line_count, 2);
        assert_eq!(snapshot.open_files[0].visible_len, 2);
        assert_eq!(snapshot.open_files[0].match_count, 0);
        assert!(snapshot.open_files[0].layers.is_empty());

        let (_, result) = host
            .execute(
                "read-fresh",
                None,
                RpcCommand::ReadVisibleLines {
                    file_id: "f".into(),
                    start_line: 0,
                    count: 2,
                    session_id: None,
                    revision: None,
                },
                None,
            )
            .await
            .unwrap();
        match result {
            RpcResult::VisibleLines { lines } => {
                let texts: Vec<_> = lines
                    .rows
                    .into_iter()
                    .filter_map(|row| row.map(|r| r.content))
                    .collect();
                assert_eq!(texts, vec!["fresh one", "fresh two"]);
            }
            other => panic!("unexpected result: {other:?}"),
        }
    }

    #[tokio::test]
    async fn rapid_close_reopen_cycles_leave_no_stale_sessions() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file = temp_log("alpha\nbeta\ngamma\n");
        let path = file.path().to_str().unwrap().to_string();
        for cycle in 0..25 {
            open_via_host(&host, "f", &path).await;
            let res = host
                .execute(
                    &format!("close-{cycle}"),
                    None,
                    RpcCommand::CloseFile { file_id: "f".into() },
                    None,
                )
                .await
                .unwrap();
            assert!(matches!(res.1, RpcResult::Ack { ok: true }));
            assert!(state.get_session("f").is_none());
        }
        let snapshot = host.snapshot().await.unwrap();
        assert!(snapshot.open_files.is_empty());
        assert_eq!(state.sessions.lock().unwrap().len(), 0);
        let error = host
            .execute(
                "read-after-close",
                None,
                RpcCommand::ReadVisibleLines {
                    file_id: "f".into(),
                    start_line: 0,
                    count: 1,
                    session_id: None,
                    revision: None,
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(error.code, RpcErrorCode::NotFound);
    }

    #[tokio::test]
    async fn snapshot_serializes_no_absolute_paths() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let file = temp_log("alpha\nbeta\n");
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;
        let snapshot = host.snapshot().await.unwrap();
        let text = serde_json::to_string(&snapshot).unwrap();
        let path = file.path().to_string_lossy().to_string();
        assert!(!text.contains(&path), "快照不应包含绝对路径: {text}");
        assert!(text.contains("\"sourceId\":\"src-"));
    }

    #[tokio::test]
    async fn invalid_log_open_conversion_and_derived_traceability() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let dir = tempfile::tempdir().unwrap();
        let bad = dir.path().join("bad.log");
        std::fs::write(&bad, b"ERROR bad \x81\x00 byte\nINFO normal line\n").unwrap();
        let bad_path = bad.to_string_lossy().to_string();
        let before = host.snapshot().await.unwrap();

        let error = host
            .execute(
                "open-bad",
                None,
                RpcCommand::OpenFile {
                    file_id: "bad".into(),
                    path: bad_path.clone(),
                    encoding: None,
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(error.code, RpcErrorCode::InvalidTextFile);
        let inspection = error.inspection.expect("invalid log error must carry inspection");
        assert_eq!(inspection.status, "invalid_text");
        assert!(inspection.convertible);
        assert_eq!(inspection.invalid_bytes, 1);
        assert_eq!(inspection.nul_count, 1);
        let after = host.snapshot().await.unwrap();
        assert_eq!(after.workspace_revision, before.workspace_revision);
        assert!(after.open_files.is_empty());
        assert!(state.current_workspace_dir().is_none());
        assert!(!dir.path().join(".loglayer").exists());

        let (_, inspected) = host
            .execute(
                "inspect-bad",
                None,
                RpcCommand::InspectTextFile {
                    path: bad_path.clone(),
                    encoding: Some("utf-8".into()),
                },
                None,
            )
            .await
            .unwrap();
        let RpcResult::TextInspection { inspection } = inspected else {
            panic!("unexpected inspect result");
        };
        assert_eq!(inspection.status, "invalid_text");
        let snap_dto = inspection.snapshot.clone().expect("snapshot");
        let (_, started) = host
            .execute(
                "convert-bad",
                None,
                RpcCommand::ConvertInvalidLog {
                    path: bad_path.clone(),
                    encoding: Some("utf-8".into()),
                    policy_id: "replace-invalid-nul-v1".into(),
                    snapshot: snap_dto.clone(),
                },
                None,
            )
            .await
            .unwrap();
        let RpcResult::ConversionStarted { operation } = started else {
            panic!("unexpected start result");
        };
        let op_id = operation.operation_id;
        let mut finished = None;
        for _ in 0..200 {
            let (_, current) = host
                .execute(
                    "poll-convert",
                    None,
                    RpcCommand::GetInvalidLogConversion {
                        operation_id: op_id.clone(),
                    },
                    None,
                )
                .await
                .unwrap();
            let RpcResult::ConversionOperation { operation: Some(op) } = current else {
                panic!("missing operation");
            };
            if op.status == "succeeded" || op.status == "failed" || op.status == "cancelled" {
                finished = Some(op);
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let finished = finished.expect("conversion did not finish");
        assert_eq!(finished.status, "succeeded", "error: {:?}", finished.error);
        let result = finished.result.expect("conversion result");
        let output_path = result.output_path.expect("outputPath");
        let output_bytes = std::fs::read(&output_path).unwrap();
        assert!(!output_bytes.contains(&0));
        let output_text = String::from_utf8(output_bytes).unwrap();
        assert!(output_text.contains('\u{FFFD}'));
        assert!(output_text.contains('\u{2400}'));
        assert_eq!(
            std::fs::read(&bad).unwrap(),
            b"ERROR bad \x81\x00 byte\nINFO normal line\n"
        );

        let (_, opened) = host
            .execute(
                "open-derived",
                None,
                RpcCommand::OpenFile {
                    file_id: "derived".into(),
                    path: output_path.clone(),
                    encoding: Some("utf-8".into()),
                },
                None,
            )
            .await
            .unwrap();
        let RpcResult::FileInfo { file } = opened else {
            panic!("unexpected derived open result");
        };
        let converted = file.converted_from.expect("converted metadata");
        assert!(converted.source_path.ends_with("bad.log"));
        assert_eq!(converted.policy_id.as_deref(), Some("replace-invalid-nul-v1"));
        assert_eq!(converted.replacements.get("invalidBytes"), Some(&1));
        assert_eq!(converted.replacements.get("nulCount"), Some(&1));

        let (_, lines) = host
            .execute(
                "derived-lines",
                None,
                RpcCommand::GetLinesByIndices {
                    file_id: "derived".into(),
                    indices: vec![0, 1],
                },
                None,
            )
            .await
            .unwrap();
        let RpcResult::LinesByIndices { rows } = lines else {
            panic!("unexpected lines result");
        };
        assert!(rows[0].text.contains("bad \u{FFFD}\u{2400} byte"));
        assert_eq!(rows[1].text, "INFO normal line");
    }

    #[tokio::test]
    async fn encoding_switch_rejects_invalid_target_and_preserves_session() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gbk.log");
        let gbk: [u8; 31] = [
            180, 237, 206, 243, 200, 213, 214, 190, 188, 199, 194, 188, 32, 214, 208, 206, 196,
            196, 218, 200, 221, 32, 181, 199, 194, 188, 202, 167, 176, 220, 10,
        ];
        std::fs::write(&path, &gbk).unwrap();
        open_via_host(&host, "gbk", path.to_str().unwrap()).await;
        let error = host
            .execute(
                "switch-wrong",
                None,
                RpcCommand::SetFileEncoding {
                    file_id: "gbk".into(),
                    encoding: "utf-8".into(),
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(error.code, RpcErrorCode::EncodingMismatch);
        let inspection = error.inspection.expect("inspection");
        assert_eq!(inspection.status, "encoding_mismatch");
        assert_eq!(inspection.recommended_encoding.as_deref(), Some("gbk"));
        let snap = state.file_snapshot("gbk").unwrap();
        assert_eq!(snap.encoding, "gbk");
        let (_, lines) = host
            .execute(
                "read-gbk",
                None,
                RpcCommand::GetLinesByIndices {
                    file_id: "gbk".into(),
                    indices: vec![0],
                },
                None,
            )
            .await
            .unwrap();
        let RpcResult::LinesByIndices { rows } = lines else {
            panic!("unexpected lines result");
        };
        assert!(rows[0].text.contains("错误日志记录 中文内容 登录失败"));

        let (_, switched) = host
            .execute(
                "switch-auto",
                None,
                RpcCommand::SetFileEncoding {
                    file_id: "gbk".into(),
                    encoding: "auto".into(),
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(switched, RpcResult::Ack { ok: true }));
        assert_eq!(state.file_snapshot("gbk").unwrap().encoding, "gbk");
    }

    #[tokio::test]
    async fn unavailable_workspace_degrades_open_and_conversion_fallback() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(".loglayer"), b"blocked").unwrap();
        let valid = dir.path().join("ok.log");
        std::fs::write(&valid, b"alpha\nbeta\n").unwrap();
        open_via_host(&host, "ok", valid.to_str().unwrap()).await;

        let put = host
            .execute(
                "put-state",
                None,
                RpcCommand::PutWorkspaceState {
                    folder_path: Some(dir.path().to_string_lossy().to_string()),
                    key: "layout".into(),
                    value: "x".into(),
                },
                None,
            )
            .await;
        assert!(put.is_err() || matches!(put.unwrap().1, RpcResult::Ack { ok: false }));

        let bad = dir.path().join("bad.log");
        std::fs::write(&bad, b"ERROR bad \x81\n").unwrap();
        let (_, inspected) = host
            .execute(
                "inspect-fallback",
                None,
                RpcCommand::InspectTextFile {
                    path: bad.to_string_lossy().to_string(),
                    encoding: Some("utf-8".into()),
                },
                None,
            )
            .await
            .unwrap();
        let RpcResult::TextInspection { inspection } = inspected else {
            panic!("unexpected inspection");
        };
        let (_, started) = host
            .execute(
                "convert-fallback",
                None,
                RpcCommand::ConvertInvalidLog {
                    path: bad.to_string_lossy().to_string(),
                    encoding: Some("utf-8".into()),
                    policy_id: "replace-invalid-nul-v1".into(),
                    snapshot: inspection.snapshot.unwrap(),
                },
                None,
            )
            .await
            .unwrap();
        let RpcResult::ConversionStarted { operation } = started else {
            panic!("unexpected start result");
        };
        let mut output = None;
        for _ in 0..200 {
            let (_, current) = host
                .execute(
                    "poll-fallback",
                    None,
                    RpcCommand::GetInvalidLogConversion {
                        operation_id: operation.operation_id.clone(),
                    },
                    None,
                )
                .await
                .unwrap();
            let RpcResult::ConversionOperation { operation: Some(op) } = current else {
                panic!("missing op");
            };
            if op.status == "succeeded" {
                output = op.result.and_then(|r| r.output_path);
                break;
            }
            if op.status == "failed" || op.status == "cancelled" {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let output = output.expect("fallback conversion should succeed");
        let resolved_dir = std::fs::canonicalize(dir.path()).unwrap();
        assert!(!std::path::Path::new(&output).starts_with(&resolved_dir));
        assert!(std::path::Path::new(&output).is_file());
        let _ = std::fs::remove_file(&output);
        let _ = std::fs::remove_file(format!("{output}.json"));
    }

    async fn level_stats_via_host(host: &Arc<WorkspaceHost>, file_id: &str) -> BTreeMap<String, u64> {
        let (_, result) = host
            .execute(
                "stats",
                None,
                RpcCommand::GetLogLevelStats {
                    file_id: file_id.into(),
                },
                None,
            )
            .await
            .unwrap();
        match result {
            RpcResult::LogLevelStats { stats } => stats,
            other => panic!("unexpected level stats result: {other:?}"),
        }
    }

    #[tokio::test]
    async fn log_level_stats_uses_highest_priority_and_caches_by_source_version() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file = temp_log(
            "WARN slow then ERROR boom\nERROR ERROR repeated\nfatal lower case\nINFO ok\nDEBUG trace TRACE\nplain line\n",
        );
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;

        let stats = level_stats_via_host(&host, "f").await;
        assert_eq!(
            stats.get("ERROR"),
            Some(&2),
            "WARN+ERROR 行计入 ERROR，重复 ERROR 只计一次: {stats:?}"
        );
        assert_eq!(stats.get("WARN"), Some(&0), "每行只计最高优先级: {stats:?}");
        assert_eq!(stats.get("FATAL"), Some(&1));
        assert_eq!(stats.get("INFO"), Some(&1));
        assert_eq!(stats.get("DEBUG"), Some(&1));
        assert_eq!(stats.get("TRACE"), Some(&0));

        let first = state.cache_sources_snapshot();
        let entry = first
            .get("level_stats")
            .expect("诊断必须包含 level_stats 缓存来源统计");
        assert_eq!((entry.memory_hit, entry.computed), (0, 1));

        let cached = level_stats_via_host(&host, "f").await;
        assert_eq!(cached, stats);
        let second = state.cache_sources_snapshot();
        let entry = second.get("level_stats").unwrap();
        assert_eq!(
            (entry.memory_hit, entry.computed),
            (1, 1),
            "同版本重复请求必须命中缓存不重扫"
        );

        // 追加后版本变化 → 重新统计并包含新增行
        {
            use std::io::Write as _;
            let mut handle = std::fs::OpenOptions::new()
                .append(true)
                .open(file.path())
                .unwrap();
            handle.write_all(b"FATAL appended failure\n").unwrap();
            handle.flush().unwrap();
        }
        host.execute(
            "stats-watch",
            None,
            RpcCommand::CheckFileWatch {
                file_id: "f".into(),
            },
            None,
        )
        .await
        .unwrap();
        let after_append = level_stats_via_host(&host, "f").await;
        assert_eq!(after_append.get("FATAL"), Some(&2));
        let third = state.cache_sources_snapshot();
        let entry = third.get("level_stats").unwrap();
        assert_eq!(
            (entry.memory_hit, entry.computed),
            (1, 2),
            "版本变化必须失效重算"
        );

        // 清理缓存后必须重新计算
        host.execute("stats-clear", None, RpcCommand::ClearCache, None)
            .await
            .unwrap();
        let after_clear = level_stats_via_host(&host, "f").await;
        assert_eq!(after_clear, after_append);
        let fourth = state.cache_sources_snapshot();
        let entry = fourth.get("level_stats").unwrap();
        assert_eq!(
            (entry.memory_hit, entry.computed),
            (1, 3),
            "ClearCache 必须清空级别统计缓存"
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn workspace_search_and_folder_listing_do_not_follow_symlinks_outside_allowed_root() {
        let base = tempfile::tempdir().unwrap();
        let workspace = base.path().join("workspace");
        let outside = base.path().join("outside");
        std::fs::create_dir_all(&workspace).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(
            outside.join("secret.log"),
            "TOP SECRET outside content\n",
        )
        .unwrap();
        std::os::unix::fs::symlink(
            outside.join("secret.log"),
            workspace.join("leak-file.log"),
        )
        .unwrap();
        std::os::unix::fs::symlink(&outside, workspace.join("leak-dir")).unwrap();
        let workspace_canonical = std::fs::canonicalize(&workspace).unwrap();

        let state = Arc::new(AppState::new());
        let mut policy = crate::access::AccessPolicy::default();
        policy.allowed_roots = vec![workspace_canonical];
        state.set_access_policy(policy);
        let host = WorkspaceHost::spawn(state);

        let (_, result) = host
            .execute(
                "ws-search-symlink",
                None,
                RpcCommand::SearchWorkspace {
                    root: workspace.to_string_lossy().to_string(),
                    query: "SECRET".into(),
                    regex: false,
                    case_sensitive: false,
                    whole_word: false,
                    max_results: 100,
                },
                None,
            )
            .await
            .unwrap();
        match result {
            RpcResult::WorkspaceSearch { result } => {
                assert_eq!(
                    result.total, 0,
                    "allowed-root 内符号链接不得泄漏外部文件内容: {:?}",
                    result.files
                );
            }
            other => panic!("unexpected workspace search result: {other:?}"),
        }

        let (_, listed) = host
            .execute(
                "list-logs-symlink",
                None,
                RpcCommand::ListLogsInFolder {
                    path: workspace.to_string_lossy().to_string(),
                },
                None,
            )
            .await
            .unwrap();
        let serialized = serde_json::to_string(&listed).unwrap();
        assert!(
            !serialized.contains("secret.log"),
            "目录递归列表不得跟随符号链接逃逸到白名单外: {serialized}"
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn export_logs_rejects_dangling_symlink_escape_outside_allowed_root() {
        let base = tempfile::tempdir().unwrap();
        let workspace = base.path().join("workspace");
        let outside = base.path().join("outside");
        std::fs::create_dir_all(&workspace).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        let source = workspace.join("app.log");
        std::fs::write(&source, "alpha\nbeta\n").unwrap();
        let outside_target = outside.join("leaked-export.txt");
        let escape = workspace.join("escape.txt");
        std::os::unix::fs::symlink(&outside_target, &escape).unwrap();

        let state = Arc::new(AppState::new());
        let mut policy = crate::access::AccessPolicy::default();
        policy.allowed_roots = vec![std::fs::canonicalize(&workspace).unwrap()];
        state.set_access_policy(policy);
        let host = WorkspaceHost::spawn(state);
        open_via_host(&host, "f", source.to_str().unwrap()).await;

        let error = host
            .execute(
                "export-symlink-escape",
                None,
                RpcCommand::ExportLogs {
                    file_id: "f".into(),
                    output_path: escape.to_string_lossy().to_string(),
                    format: ProtoExportFormat::Txt,
                    include_line_numbers: false,
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(
            error.code,
            RpcErrorCode::Unauthorized,
            "悬空符号链接指向白名单外必须按越界路径拒绝: {error:?}"
        );
        assert!(
            !outside_target.exists(),
            "拒绝后不得在白名单外创建导出目标文件"
        );
    }

    #[tokio::test]
    async fn workspace_search_crlf_matches_anchored_regex_and_strips_trailing_cr() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("crlf.log"),
            "first\r\nERROR timeout\r\nlast\r\n",
        )
        .unwrap();
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);

        for (request_id, query, regex) in [
            ("ws-crlf-anchored", "^ERROR timeout$", true),
            ("ws-crlf-literal", "timeout", false),
        ] {
            let (_, result) = host
                .execute(
                    request_id,
                    None,
                    RpcCommand::SearchWorkspace {
                        root: dir.path().to_string_lossy().to_string(),
                        query: query.into(),
                        regex,
                        case_sensitive: true,
                        whole_word: false,
                        max_results: 100,
                    },
                    None,
                )
                .await
                .unwrap();
            match result {
                RpcResult::WorkspaceSearch { result } => {
                    assert_eq!(result.total, 1, "query={query}: {:?}", result.files);
                    let file = &result.files[0];
                    assert_eq!(file.matches.len(), 1);
                    assert_eq!(file.matches[0].line, 2);
                    assert_eq!(
                        file.matches[0].content, "ERROR timeout",
                        "工作区搜索匹配行内容不得包含行尾 \\r"
                    );
                }
                other => panic!("unexpected result: {other:?}"),
            }
        }
    }

    #[tokio::test]
    async fn workspace_search_preserves_line_leading_bom_in_content() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("bom.log"),
            b"first\n\xef\xbb\xbfERROR beta\nlast\n",
        )
        .unwrap();
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        for (request_id, query, regex) in [
            ("ws-bom-content", "ERROR", false),
            ("ws-bom-anchored", "^\u{feff}ERROR", true),
        ] {
            let (_, result) = host
                .execute(
                    request_id,
                    None,
                    RpcCommand::SearchWorkspace {
                        root: dir.path().to_string_lossy().to_string(),
                        query: query.into(),
                        regex,
                        case_sensitive: true,
                        whole_word: false,
                        max_results: 100,
                    },
                    None,
                )
                .await
                .unwrap();
            match result {
                RpcResult::WorkspaceSearch { result } => {
                    assert_eq!(result.total, 1, "query={query}: {:?}", result.files);
                    assert_eq!(result.files[0].matches[0].line, 2);
                    assert_eq!(
                        result.files[0].matches[0].content, "\u{feff}ERROR beta",
                        "工作区搜索结果内容必须保留行首 U+FEFF"
                    );
                }
                other => panic!("unexpected result: {other:?}"),
            }
        }
    }

    #[tokio::test]
    async fn workspace_search_truncates_oversized_match_content_by_utf8_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let ascii_line = format!("{}ERROR{}\n", "x".repeat(4000), "y".repeat(8000));
        let utf8_long_line = format!("{}ERROR\n", "中".repeat(4000));
        std::fs::write(
            dir.path().join("long.log"),
            format!("ERROR short\n{ascii_line}{utf8_long_line}"),
        )
        .unwrap();
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let (_, result) = host
            .execute(
                "ws-long-content",
                None,
                RpcCommand::SearchWorkspace {
                    root: dir.path().to_string_lossy().to_string(),
                    query: "ERROR".into(),
                    regex: false,
                    case_sensitive: true,
                    whole_word: false,
                    max_results: 100,
                },
                None,
            )
            .await
            .unwrap();
        match result {
            RpcResult::WorkspaceSearch { result } => {
                assert_eq!(result.total, 3);
                let contents: Vec<&str> = result.files[0]
                    .matches
                    .iter()
                    .map(|m| m.content.as_str())
                    .collect();
                assert_eq!(contents[0], "ERROR short");
                let expected_ascii = format!(
                    "{}ERROR{}{}",
                    "x".repeat(4000),
                    "y".repeat(5995),
                    "... [truncated]"
                );
                assert_eq!(contents[1], expected_ascii);
                let expected_utf8 = format!("{}... [truncated]", "中".repeat(3333));
                assert_eq!(contents[2], expected_utf8);
                for content in contents {
                    assert!(content.len() <= 10_000 + "... [truncated]".len());
                }
            }
            other => panic!("unexpected result: {other:?}"),
        }
    }

    #[tokio::test]
    async fn workspace_search_invalid_regex_reports_readable_error() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("app.log"), "ERROR alpha\n").unwrap();
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let err = host
            .execute(
                "ws-invalid-regex",
                None,
                RpcCommand::SearchWorkspace {
                    root: dir.path().to_string_lossy().to_string(),
                    query: "[".into(),
                    regex: true,
                    case_sensitive: false,
                    whole_word: false,
                    max_results: 100,
                },
                None,
            )
            .await
            .expect_err("非法正则应返回错误");
        assert_eq!(err.code, RpcErrorCode::InvalidInput);
        assert!(
            err.message.contains("搜索表达式无效"),
            "错误文案应包含可读中文语义（旧实现为“搜索表达式无效: ...”）: {}",
            err.message
        );
    }

    #[tokio::test]
    async fn workspace_search_matches_decompressed_gzip_log_content() {
        use std::io::Write as _;
        let dir = tempfile::tempdir().unwrap();
        let mut encoder =
            flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        encoder
            .write_all(b"alpha line\nneedle in gzip log\nomega line\n")
            .unwrap();
        let compressed = encoder.finish().unwrap();
        let gz_path = dir.path().join("app.log.gz");
        std::fs::write(&gz_path, compressed).unwrap();
        // 损坏 .gz 应被跳过，普通日志仍正常命中
        std::fs::write(dir.path().join("bad.log.gz"), b"not a gzip file").unwrap();
        std::fs::write(dir.path().join("plain.log"), b"needle in plain log\n").unwrap();

        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let (_, result) = host
            .execute(
                "ws-search-gz",
                None,
                RpcCommand::SearchWorkspace {
                    root: dir.path().to_string_lossy().to_string(),
                    query: "needle".into(),
                    regex: false,
                    case_sensitive: false,
                    whole_word: false,
                    max_results: 100,
                },
                None,
            )
            .await
            .unwrap();
        match result {
            RpcResult::WorkspaceSearch { result } => {
                assert_eq!(
                    result.total, 2,
                    "gzip 与普通日志各命中 1 条，损坏 gzip 跳过: {:?}",
                    result.files
                );
                let gz_file = result
                    .files
                    .iter()
                    .find(|f| f.name == "app.log.gz")
                    .expect("结果应包含 app.log.gz");
                assert!(gz_file.path.ends_with("app.log.gz"), "结果路径应为原始 .gz: {}", gz_file.path);
                assert_eq!(gz_file.matches[0].line, 2);
                assert!(gz_file.matches[0].content.contains("needle in gzip log"));
                let plain = result
                    .files
                    .iter()
                    .find(|f| f.name == "plain.log")
                    .expect("结果应包含 plain.log");
                assert_eq!(plain.matches[0].line, 1);
                assert!(result.files.iter().all(|f| f.name != "bad.log.gz"));
            }
            other => panic!("unexpected workspace search result: {other:?}"),
        }
    }

    #[tokio::test]
    async fn workspace_search_exact_limit_is_not_marked_truncated() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.log"), "hit 1\nhit 2\nmiss\n").unwrap();
        std::fs::write(dir.path().join("b.log"), "nothing here\n").unwrap();
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let (_, exact) = host
            .execute(
                "ws-limit-exact",
                None,
                RpcCommand::SearchWorkspace {
                    root: dir.path().to_string_lossy().to_string(),
                    query: "hit".into(),
                    regex: false,
                    case_sensitive: true,
                    whole_word: false,
                    max_results: 2,
                },
                None,
            )
            .await
            .unwrap();
        match exact {
            RpcResult::WorkspaceSearch { result } => {
                assert_eq!(result.total, 2);
                assert!(
                    !result.truncated,
                    "恰好等于上限且无更多匹配时不得误报 truncated: {:?}",
                    result.files
                );
            }
            other => panic!("unexpected workspace search result: {other:?}"),
        }

        let (_, limited) = host
            .execute(
                "ws-limit-over",
                None,
                RpcCommand::SearchWorkspace {
                    root: dir.path().to_string_lossy().to_string(),
                    query: "hit".into(),
                    regex: false,
                    case_sensitive: true,
                    whole_word: false,
                    max_results: 1,
                },
                None,
            )
            .await
            .unwrap();
        match limited {
            RpcResult::WorkspaceSearch { result } => {
                assert_eq!(result.total, 1);
                assert!(result.truncated, "存在超过上限的匹配时必须标记 truncated");
            }
            other => panic!("unexpected workspace search result: {other:?}"),
        }
    }

    #[tokio::test]
    async fn workspace_search_zero_max_results_returns_empty_and_truncated() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.log"), "needle here\nplain\n").unwrap();
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let (_, zero) = host
            .execute(
                "ws-limit-zero",
                None,
                RpcCommand::SearchWorkspace {
                    root: dir.path().to_string_lossy().to_string(),
                    query: "needle".into(),
                    regex: false,
                    case_sensitive: true,
                    whole_word: false,
                    max_results: 0,
                },
                None,
            )
            .await
            .unwrap();
        match zero {
            RpcResult::WorkspaceSearch { result } => {
                assert_eq!(result.total, 0, "max_results=0 时不得返回任何匹配: {:?}", result);
                assert!(result.files.is_empty(), "max_results=0 时文件分组也必须为空: {:?}", result);
                assert!(result.truncated, "仍有匹配未返回时必须标记 truncated: {:?}", result);
            }
            other => panic!("unexpected workspace search result: {other:?}"),
        }

        // 没有匹配时 max_results=0 不应误报截断。
        let empty_dir = tempfile::tempdir().unwrap();
        std::fs::write(empty_dir.path().join("a.log"), "plain only\n").unwrap();
        let (_, no_match) = host
            .execute(
                "ws-limit-zero-nomatch",
                None,
                RpcCommand::SearchWorkspace {
                    root: empty_dir.path().to_string_lossy().to_string(),
                    query: "needle".into(),
                    regex: false,
                    case_sensitive: true,
                    whole_word: false,
                    max_results: 0,
                },
                None,
            )
            .await
            .unwrap();
        match no_match {
            RpcResult::WorkspaceSearch { result } => {
                assert_eq!(result.total, 0);
                assert!(!result.truncated, "无匹配时不得误报截断: {:?}", result);
            }
            other => panic!("unexpected workspace search result: {other:?}"),
        }
    }

    #[tokio::test]
    async fn workspace_search_file_scan_cap_marks_truncated() {
        let dir = tempfile::tempdir().unwrap();
        for i in 0..=2000 {
            std::fs::write(dir.path().join(format!("f{i:04}.log")), "needle\n").unwrap();
        }
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let (_, capped) = host
            .execute(
                "ws-file-cap",
                None,
                RpcCommand::SearchWorkspace {
                    root: dir.path().to_string_lossy().to_string(),
                    query: "needle".into(),
                    regex: false,
                    case_sensitive: true,
                    whole_word: false,
                    max_results: 5000,
                },
                None,
            )
            .await
            .unwrap();
        match capped {
            RpcResult::WorkspaceSearch { result } => {
                assert!(
                    result.truncated,
                    "工作区文件数超过枚举上限时必须标记 truncated，不得静默漏搜: total={} files={}",
                    result.total,
                    result.files.len()
                );
                assert!(
                    result.total >= 1 && result.total <= 2000,
                    "文件枚举上限内结果仍应返回: total={}",
                    result.total
                );
            }
            other => panic!("unexpected workspace search result: {other:?}"),
        }
    }

    #[tokio::test]
    async fn workspace_search_whole_word_uses_unicode_boundaries() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("cjk.log"),
            "发生ERROR报错\n，ERROR！\nERROR_CODE\nERROR plain\n",
        )
        .unwrap();
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let (_, result) = host
            .execute(
                "ws-whole-unicode",
                None,
                RpcCommand::SearchWorkspace {
                    root: dir.path().to_string_lossy().to_string(),
                    query: "ERROR".into(),
                    regex: false,
                    case_sensitive: true,
                    whole_word: true,
                    max_results: 100,
                },
                None,
            )
            .await
            .unwrap();
        match result {
            RpcResult::WorkspaceSearch { result } => {
                let lines: Vec<u64> = result
                    .files
                    .iter()
                    .flat_map(|file| file.matches.iter().map(|m| m.line))
                    .collect();
                assert_eq!(
                    lines,
                    vec![2, 4],
                    "整词应仅命中全角标点/空白边界行: {:?}",
                    result.files
                );
            }
            other => panic!("unexpected workspace search result: {other:?}"),
        }
    }

    async fn search_workspace_via_host(
        host: &Arc<WorkspaceHost>,
        request_id: &str,
        root: &str,
        query: &str,
        max_results: u64,
    ) -> WorkspaceSearchResultDto {
        let (_, result) = host
            .execute(
                request_id,
                None,
                RpcCommand::SearchWorkspace {
                    root: root.to_string(),
                    query: query.to_string(),
                    regex: false,
                    case_sensitive: true,
                    whole_word: false,
                    max_results,
                },
                None,
            )
            .await
            .unwrap();
        match result {
            RpcResult::WorkspaceSearch { result } => result,
            other => panic!("unexpected workspace search result: {other:?}"),
        }
    }

    fn workspace_order(root: &Path) -> Vec<PathBuf> {
        let mut out = Vec::new();
        let _ = crate::walk_workspace_files(root, &mut out, WORKSPACE_SEARCH_MAX_FILES);
        out
    }

    fn write_gzip_file(path: &Path, content: &[u8]) {
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(content).unwrap();
        let bytes = encoder.finish().unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    fn decompressed_cache_count(root: &Path) -> usize {
        let dir = root.join(".loglayer").join("decompressed");
        std::fs::read_dir(dir)
            .map(|entries| {
                entries
                    .flatten()
                    .filter(|entry| {
                        entry
                            .file_type()
                            .map(|kind| kind.is_file())
                            .unwrap_or(false)
                    })
                    .count()
            })
            .unwrap_or(0)
    }

    fn create_order_fixture(root: &Path, logs: usize, gzs: usize) -> Vec<PathBuf> {
        for index in 0..logs {
            std::fs::write(root.join(format!("item_{index:02}.log")), b"plain\n").unwrap();
        }
        for index in 0..gzs {
            write_gzip_file(&root.join(format!("archive_{index:02}.log.gz")), b"plain\n");
        }
        workspace_order(root)
    }

    fn write_matching_content(path: &Path, prefix: &str, count: usize) {
        let mut content = String::new();
        for index in 0..count {
            content.push_str(&format!("{prefix} ERROR match {index}\n"));
        }
        if is_gzip_path(path) {
            write_gzip_file(path, content.as_bytes());
        } else {
            std::fs::write(path, content).unwrap();
        }
    }

    #[tokio::test]
    async fn workspace_search_parallel_matches_serial_semantics_across_files_and_encodings() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::write(root.join("a.log"), b"INFO start\nERROR one\nERROR two\n").unwrap();
        std::fs::write(root.join("b_crlf.log"), b"x\r\nERROR crlf\r\n").unwrap();
        let mut utf16_le = b"\xff\xfe".to_vec();
        for unit in "ok\nERROR utf16\r\n中文\n".encode_utf16() {
            utf16_le.extend_from_slice(&unit.to_le_bytes());
        }
        std::fs::write(root.join("c_utf16.log"), utf16_le).unwrap();
        std::fs::write(root.join("d_only_bom.log"), b"\xef\xbb\xbf").unwrap();
        std::fs::write(root.join("e_bom16_only.log"), b"\xff\xfe").unwrap();
        std::fs::write(root.join("f_empty.log"), b"").unwrap();
        std::fs::write(
            root.join("g_bom_line.log"),
            b"first\n\xef\xbb\xbfERROR beta\nlast\n",
        )
        .unwrap();
        std::fs::write(
            root.join("h_long.log"),
            format!("{}ERROR{}\n", "x".repeat(4000), "y".repeat(8000)).into_bytes(),
        )
        .unwrap();
        std::fs::write(root.join("i_gbk.log"), b"ERROR \xd6\xd0\xce\xc4\r\nplain\n").unwrap();
        write_gzip_file(&root.join("j_archive.log.gz"), b"alpha\nERROR gzip line\n");
        std::fs::write(root.join("k_bad.log.gz"), b"not gzip").unwrap();
        std::fs::create_dir(root.join("sub")).unwrap();
        std::fs::write(root.join("sub").join("nested.log"), b"ERROR nested\n").unwrap();

        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let root_str = root.to_string_lossy().to_string();
        let _ = loglayer_core::parallel::configure_worker_limit(1);
        let single = search_workspace_via_host(&host, "ws-serial", &root_str, "ERROR", 1000).await;
        let _ = loglayer_core::parallel::configure_worker_limit(4);
        let parallel =
            search_workspace_via_host(&host, "ws-parallel", &root_str, "ERROR", 1000).await;
        let _ = loglayer_core::parallel::configure_worker_limit(4);

        assert_eq!(single.root, parallel.root);
        assert_eq!(single.query, parallel.query);
        assert_eq!(single.total, parallel.total);
        assert_eq!(single.truncated, parallel.truncated);
        assert_eq!(
            single.files, parallel.files,
            "worker=1 与多 worker 必须逐字段一致"
        );
        assert!(
            single.total >= 8,
            "fixture 应覆盖多类命中: {:?}",
            single.files
        );
    }

    async fn assert_first_file_early_stop(max_results: u64) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let order = create_order_fixture(root, 6, 4);
        let first = &order[0];
        write_matching_content(first, "first-file", max_results as usize + 1);
        for path in order.iter().skip(1) {
            write_matching_content(path, "later-file", 2);
        }
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let result = search_workspace_via_host(
            &host,
            "ws-first-early",
            &root.to_string_lossy(),
            "ERROR",
            max_results,
        )
        .await;
        assert_eq!(result.total, max_results);
        assert!(result.truncated);
        assert_eq!(result.files.len(), 1, "只应返回首文件: {:?}", result.files);
        assert_eq!(
            std::path::PathBuf::from(&result.files[0].path),
            *first,
            "结果只能来自枚举顺序的第一个文件"
        );
        let expected_cache = usize::from(is_gzip_path(first));
        assert_eq!(
            decompressed_cache_count(root),
            expected_cache,
            "首文件早截断不得触发后续 .gz 解压"
        );
    }

    #[tokio::test]
    async fn workspace_search_first_file_early_stop_max1_does_not_touch_later_files_or_gz() {
        assert_first_file_early_stop(1).await;
    }

    #[tokio::test]
    async fn workspace_search_first_file_early_stop_max200_does_not_touch_later_files_or_gz() {
        assert_first_file_early_stop(200).await;
    }

    #[tokio::test]
    async fn workspace_search_middle_file_early_stop_stops_before_later_gz() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let order = create_order_fixture(root, 8, 5);
        write_matching_content(&order[0], "no-match", 0);
        write_matching_content(&order[1], "second-file", 3);
        for path in order.iter().skip(2) {
            write_matching_content(path, "later-file", 2);
        }
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let result = search_workspace_via_host(
            &host,
            "ws-middle-early",
            &root.to_string_lossy(),
            "ERROR",
            1,
        )
        .await;
        assert_eq!(result.total, 1);
        assert!(result.truncated);
        assert_eq!(result.files.len(), 1);
        assert_eq!(
            std::path::PathBuf::from(&result.files[0].path),
            order[1],
            "结果必须来自第二个文件"
        );
        assert_eq!(result.files[0].matches[0].line, 1);
        let expected_cache = order.iter().take(2).filter(|p| is_gzip_path(p)).count();
        assert_eq!(
            decompressed_cache_count(root),
            expected_cache,
            "第二个文件早截断后不得解压后续 .gz"
        );
    }

    #[tokio::test]
    async fn workspace_search_concurrent_requests_isolated_and_worker_switch_safe() {
        let dir_a = tempfile::tempdir().unwrap();
        let dir_b = tempfile::tempdir().unwrap();
        for index in 0..20 {
            std::fs::write(
                dir_a.path().join(format!("a{index}.log")),
                format!("alpha {index}\n"),
            )
            .unwrap();
            std::fs::write(
                dir_b.path().join(format!("b{index}.log")),
                format!("beta {index}\n"),
            )
            .unwrap();
        }
        let _ = loglayer_core::parallel::configure_worker_limit(1);
        let root_a = dir_a.path().to_string_lossy().to_string();
        let root_b = dir_b.path().to_string_lossy().to_string();
        let task_a = tokio::spawn(search_workspace_impl(
            root_a.clone(),
            "alpha".into(),
            false,
            true,
            false,
            100,
        ));
        let task_b = tokio::spawn(search_workspace_impl(
            root_b.clone(),
            "beta".into(),
            false,
            true,
            false,
            100,
        ));
        let _ = loglayer_core::parallel::configure_worker_limit(4);
        let (result_a, result_b) =
            tokio::time::timeout(std::time::Duration::from_secs(10), async {
                (
                    task_a.await.unwrap().unwrap(),
                    task_b.await.unwrap().unwrap(),
                )
            })
            .await
            .expect("并发搜索不得死锁");
        let _ = loglayer_core::parallel::configure_worker_limit(4);

        assert_eq!(result_a.total, 20);
        assert!(result_a
            .files
            .iter()
            .all(|file| file.path.starts_with(&root_a)));
        assert!(result_a
            .files
            .iter()
            .flat_map(|file| file.matches.iter())
            .all(|entry| entry.content.starts_with("alpha ")));
        assert_eq!(result_b.total, 20);
        assert!(result_b
            .files
            .iter()
            .all(|file| file.path.starts_with(&root_b)));
        assert!(result_b
            .files
            .iter()
            .flat_map(|file| file.matches.iter())
            .all(|entry| entry.content.starts_with("beta ")));
    }

    #[tokio::test]
    async fn read_visible_lines_and_search_range_clamp_oversized_requests() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let mut content = String::new();
        for i in 0..12_000 {
            content.push_str(&format!("match line {i}\n"));
        }
        let file = temp_log(&content);
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;

        let (_, read_result) = host
            .execute(
                "read-huge-window",
                None,
                RpcCommand::ReadVisibleLines {
                    file_id: "f".into(),
                    start_line: 0,
                    count: 1_000_000,
                    session_id: None,
                    revision: None,
                },
                None,
            )
            .await
            .unwrap();
        let rows = match read_result {
            RpcResult::VisibleLines { lines } => lines.rows,
            other => panic!("unexpected visible lines result: {other:?}"),
        };
        assert_eq!(rows.len(), 2_000, "超大可见行窗口必须限制在 2000 行");

        // 极大 u64 在 32/64 位平台都必须安全钳制，不得因 usize 截断改变上限。
        let (_, read_max_result) = host
            .execute(
                "read-u64-max-window",
                None,
                RpcCommand::ReadVisibleLines {
                    file_id: "f".into(),
                    start_line: 0,
                    count: u64::MAX,
                    session_id: None,
                    revision: None,
                },
                None,
            )
            .await
            .unwrap();
        match read_max_result {
            RpcResult::VisibleLines { lines } => assert_eq!(lines.rows.len(), 2_000),
            other => panic!("unexpected visible lines result: {other:?}"),
        }

        let (_, normal_result) = host
            .execute(
                "read-normal-window",
                None,
                RpcCommand::ReadVisibleLines {
                    file_id: "f".into(),
                    start_line: 0,
                    count: 3,
                    session_id: None,
                    revision: None,
                },
                None,
            )
            .await
            .unwrap();
        match normal_result {
            RpcResult::VisibleLines { lines } => assert_eq!(lines.rows.len(), 3),
            other => panic!("unexpected visible lines result: {other:?}"),
        }

        host.execute(
            "search-view",
            None,
            view_layers(
                vec![],
                Some(SearchConfigDto {
                    query: "match".into(),
                    regex: false,
                    case_sensitive: false,
                    whole_word: false,
                    mode: SearchMode::Highlight,
                    include_hidden: false,
                }),
            ),
            None,
        )
        .await
        .unwrap();
        let (_, range_result) = host
            .execute(
                "search-range-huge",
                None,
                RpcCommand::GetSearchMatchesRange {
                    file_id: "f".into(),
                    start_rank: 0,
                    count: 1_000_000,
                },
                None,
            )
            .await
            .unwrap();
        match range_result {
            RpcResult::SearchRanks { ranks } => {
                assert_eq!(ranks.len(), 10_000, "超大搜索范围请求必须限制在 10000 条");
                assert_eq!(ranks.first().copied(), Some(0));
            }
            other => panic!("unexpected search ranks result: {other:?}"),
        }
    }

    #[tokio::test]
    async fn filtered_view_maps_physical_and_visual_line_indexes_both_ways() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let mut content = String::new();
        for i in 0..100 {
            let tag = if i % 10 == 0 { "ERROR" } else { "INFO" };
            content.push_str(&format!("{tag} line {i}\n"));
        }
        let file = temp_log(&content);
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;

        // 过滤前：物理行号与可视索引一一对应。
        let (_, unfiltered) = host
            .execute(
                "v2p-unfiltered",
                None,
                RpcCommand::VisualToPhysicalIndex {
                    file_id: "f".into(),
                    visual_index: 7,
                },
                None,
            )
            .await
            .unwrap();
        match unfiltered {
            RpcResult::PhysicalIndex { physical_index } => assert_eq!(physical_index, 7),
            other => panic!("unexpected result: {other:?}"),
        }

        // 仅保留 ERROR（物理行 0,10,...,90），验证物理 <-> 可视双向换算。
        host.execute(
            "filter",
            None,
            view_layers(vec![layer_filter("ERROR")], None),
            None,
        )
        .await
        .unwrap();
        let (_, forward) = host
            .execute(
                "p2v",
                None,
                RpcCommand::PhysicalToVisualIndex {
                    file_id: "f".into(),
                    physical_index: 90,
                },
                None,
            )
            .await
            .unwrap();
        match forward {
            RpcResult::VisualIndex { visual_index } => assert_eq!(visual_index, 9),
            other => panic!("unexpected result: {other:?}"),
        }
        for (visual, physical) in [(0u64, 0i64), (1, 10), (9, 90)] {
            let (_, backwards) = host
                .execute(
                    &format!("v2p-{visual}"),
                    None,
                    RpcCommand::VisualToPhysicalIndex {
                        file_id: "f".into(),
                        visual_index: visual,
                    },
                    None,
                )
                .await
                .unwrap();
            match backwards {
                RpcResult::PhysicalIndex { physical_index } => {
                    assert_eq!(physical_index, physical)
                }
                other => panic!("unexpected result: {other:?}"),
            }
        }
        let (_, out_of_range) = host
            .execute(
                "v2p-oob",
                None,
                RpcCommand::VisualToPhysicalIndex {
                    file_id: "f".into(),
                    visual_index: 10,
                },
                None,
            )
            .await
            .unwrap();
        assert!(
            matches!(
                out_of_range,
                RpcResult::PhysicalIndex {
                    physical_index: -1
                }
            ),
            "越界可视索引必须返回 -1: {out_of_range:?}"
        );
        let (_, missing_file) = host
            .execute(
                "v2p-missing",
                None,
                RpcCommand::VisualToPhysicalIndex {
                    file_id: "missing".into(),
                    visual_index: 0,
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(
            missing_file,
            RpcResult::PhysicalIndex {
                physical_index: -1
            }
        ));
    }

    #[tokio::test]
    async fn rpc_numeric_bounds_clamp_negative_zero_and_overflow_requests() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let mut content = String::new();
        for i in 0..12_000 {
            content.push_str(&format!("match line {i}\n"));
        }
        let file = temp_log(&content);
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;
        host.execute(
            "search-view",
            None,
            view_layers(
                vec![],
                Some(SearchConfigDto {
                    query: "match".into(),
                    regex: false,
                    case_sensitive: false,
                    whole_word: false,
                    mode: SearchMode::Highlight,
                    include_hidden: false,
                }),
            ),
            None,
        )
        .await
        .unwrap();

        for (id, start_rank, count) in [
            ("range-zero-count", 0u64, 0u64),
            ("range-out-of-range", 12_000u64, 5u64),
            ("range-huge-start", u64::MAX, 5u64),
        ] {
            let (_, result) = host
                .execute(
                    id,
                    None,
                    RpcCommand::GetSearchMatchesRange {
                        file_id: "f".into(),
                        start_rank,
                        count,
                    },
                    None,
                )
                .await
                .unwrap();
            match result {
                RpcResult::SearchRanks { ranks } => assert!(
                    ranks.is_empty(),
                    "{id}: 非法/越界范围必须返回空结果，实际 {} 条",
                    ranks.len()
                ),
                other => panic!("unexpected search ranks result: {other:?}"),
            }
        }

        let (_, normal_range) = host
            .execute(
                "range-normal-slice",
                None,
                RpcCommand::GetSearchMatchesRange {
                    file_id: "f".into(),
                    start_rank: 10,
                    count: 3,
                },
                None,
            )
            .await
            .unwrap();
        match normal_range {
            RpcResult::SearchRanks { ranks } => assert_eq!(ranks, vec![10, 11, 12]),
            other => panic!("unexpected search ranks result: {other:?}"),
        }

        let (_, normal_page) = host
            .execute(
                "page-normal-slice",
                None,
                RpcCommand::GetSearchResultsPage {
                    file_id: "f".into(),
                    start_rank: 2,
                    count: 2,
                },
                None,
            )
            .await
            .unwrap();
        match normal_page {
            RpcResult::SearchPage { rows } => assert_eq!(rows.len(), 2),
            other => panic!("unexpected search page result: {other:?}"),
        }

        for (id, start_rank, count) in [
            ("page-zero-count", 0i64, 0i64),
            ("page-negative-count", 0, -2),
            ("page-negative-start", -1, 5),
            ("page-huge-start", i64::MAX, 5),
        ] {
            let (_, result) = host
                .execute(
                    id,
                    None,
                    RpcCommand::GetSearchResultsPage {
                        file_id: "f".into(),
                        start_rank,
                        count,
                    },
                    None,
                )
                .await
                .unwrap();
            match result {
                RpcResult::SearchPage { rows } => assert!(
                    rows.is_empty(),
                    "{id}: 非正 count / 负起点 / 越界起点必须返回空页，实际 {} 行",
                    rows.len()
                ),
                other => panic!("unexpected search page result: {other:?}"),
            }
        }

        let overflow = host
            .execute(
                "cache-overflow",
                None,
                RpcCommand::SetCacheConfig {
                    cache_size_mb: u64::MAX,
                },
                None,
            )
            .await;
        assert!(
            overflow.is_ok(),
            "超大缓存配置必须饱和钳制而不是溢出崩溃: {overflow:?}"
        );
        let (_, ping) = host
            .execute("ping-after-overflow", None, RpcCommand::Ping, None)
            .await
            .unwrap();
        assert!(matches!(ping, RpcResult::Pong { .. }));
    }

    #[tokio::test]
    async fn clear_cache_waits_for_inflight_level_stats_and_invalidates_after() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file = temp_log("ERROR one\nINFO two\n");
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;
        let _ = level_stats_via_host(&host, "f").await;
        let seeded = state.cache_sources_snapshot();
        let entry = seeded.get("level_stats").expect("level_stats stats");
        assert_eq!((entry.memory_hit, entry.computed), (0, 1));

        // 模拟在途级别统计扫描持有会话单飞锁：ClearCache 必须等待其结束后再清空缓存，
        // 否则在途扫描完成后回写缓存会让清理后的下一次请求错误命中旧结果。
        let session_arc = state.get_session("f").expect("session f");
        let flight = session_arc.lock().unwrap().level_stats_lock.clone();
        let held = flight.lock().await;
        let mut clear = {
            let host = host.clone();
            tokio::spawn(async move {
                host.execute("stats-clear", None, RpcCommand::ClearCache, None)
                    .await
            })
        };
        let finished_early =
            tokio::time::timeout(std::time::Duration::from_millis(120), &mut clear)
                .await
                .is_ok();
        assert!(
            !finished_early,
            "ClearCache 必须等待在途级别统计扫描结束再清空缓存"
        );
        drop(held);
        clear.await.unwrap().unwrap();

        let after_clear = level_stats_via_host(&host, "f").await;
        assert_eq!(after_clear.get("ERROR"), Some(&1));
        assert_eq!(after_clear.get("INFO"), Some(&1));
        let after = state.cache_sources_snapshot();
        let entry = after.get("level_stats").expect("level_stats stats");
        assert_eq!(
            (entry.memory_hit, entry.computed),
            (0, 2),
            "ClearCache 完成后下一次统计必须重新扫描: {entry:?}"
        );
    }

    #[tokio::test]
    async fn concurrent_level_stats_requests_scan_once() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let mut content = String::new();
        for i in 0..120_000 {
            content.push_str(&format!("ERROR line {i} payload\n"));
        }
        let file = temp_log(&content);
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;
        let (first, second) = tokio::join!(
            host.execute(
                "stats-a",
                None,
                RpcCommand::GetLogLevelStats {
                    file_id: "f".into()
                },
                None
            ),
            host.execute(
                "stats-b",
                None,
                RpcCommand::GetLogLevelStats {
                    file_id: "f".into()
                },
                None
            )
        );
        for result in [first, second] {
            match result.unwrap().1 {
                RpcResult::LogLevelStats { stats } => {
                    assert_eq!(stats.get("ERROR"), Some(&120_000));
                }
                other => panic!("unexpected level stats result: {other:?}"),
            }
        }
        let snapshot = state.cache_sources_snapshot();
        let level = snapshot.get("level_stats").expect("level_stats 诊断");
        assert_eq!(
            level.computed, 1,
            "同一文件并发统计请求只应扫描一次: {level:?}"
        );
        assert_eq!(
            level.memory_hit, 1,
            "等待中的并发请求应复用扫描结果: {level:?}"
        );
    }

    #[test]
    fn read_only_blocks_only_explicit_write_commands() {
        let snapshot = loglayer_protocol::TextInspectionSnapshotDto {
            path: "/tmp/a.log".into(),
            device: 0,
            inode: 0,
            size: 0,
            mtime_ms: 0,
            cutoff_byte: 0,
            sha256: "a".repeat(64),
        };
        let blocked = [
            RpcCommand::ExportLogs {
                file_id: "f".into(),
                output_path: "/tmp/out.txt".into(),
                format: loglayer_protocol::ExportFormat::Txt,
                include_line_numbers: false,
            },
            RpcCommand::ConvertInvalidLog {
                path: "/tmp/a.log".into(),
                encoding: None,
                policy_id: "replace-invalid-nul-v1".into(),
                snapshot: snapshot.clone(),
            },
            RpcCommand::CancelInvalidLogConversion {
                operation_id: "conv-1".into(),
            },
            RpcCommand::PutWorkspaceState {
                folder_path: None,
                key: "k".into(),
                value: "v".into(),
            },
            RpcCommand::PutWorkspaceFiles {
                folder_path: None,
                files: vec![],
            },
            RpcCommand::RemoveWorkspaceFile {
                folder_path: None,
                path: "a.log".into(),
            },
            RpcCommand::ToggleBookmark {
                file_id: "f".into(),
                line_index: 0,
            },
            RpcCommand::ClearBookmarks {
                file_id: "f".into(),
            },
            RpcCommand::UpdateBookmarkComment {
                file_id: "f".into(),
                line_index: 0,
                comment: "c".into(),
            },
            RpcCommand::SetCacheConfig { cache_size_mb: 64 },
            RpcCommand::ClearCache,
            RpcCommand::SetWorkerConfig { max_workers: 2 },
        ];
        for command in blocked {
            assert!(
                command_blocked_in_read_only(&command),
                "只读模式必须阻断显式写命令: {command:?}"
            );
        }

        let allowed = [
            RpcCommand::GetSnapshot,
            RpcCommand::Ready,
            RpcCommand::CliOpenPaths { paths: vec![] },
            RpcCommand::OpenWorkspace {
                folder_path: "/tmp".into(),
            },
            RpcCommand::OpenFile {
                file_id: "f".into(),
                path: "/tmp/a.log".into(),
                encoding: None,
            },
            RpcCommand::CloseFile {
                file_id: "f".into(),
            },
            RpcCommand::SetFileEncoding {
                file_id: "f".into(),
                encoding: "utf-8".into(),
            },
            RpcCommand::ApplyView {
                file_id: "f".into(),
                layers: vec![],
                search: None,
            },
            RpcCommand::SetDecorations {
                file_id: "f".into(),
                layers: vec![],
            },
            RpcCommand::Search {
                file_id: "f".into(),
                query: "x".into(),
                regex: false,
                case_sensitive: false,
                whole_word: false,
                mode: loglayer_protocol::SearchMode::Highlight,
            },
            RpcCommand::CheckFileWatch {
                file_id: "f".into(),
            },
            RpcCommand::GetLogLevelStats {
                file_id: "f".into(),
            },
            RpcCommand::ExportVisibleContent {
                file_id: "f".into(),
                format: loglayer_protocol::ExportFormat::Txt,
                include_line_numbers: true,
            },
            RpcCommand::InspectTextFile {
                path: "/tmp/a.log".into(),
                encoding: None,
            },
            RpcCommand::GetInvalidLogConversion {
                operation_id: "conv-1".into(),
            },
        ];
        for command in allowed {
            assert!(
                !command_blocked_in_read_only(&command),
                "只读模式必须保持读取/计算/会话内命令可用: {command:?}"
            );
        }
    }

    struct HomeEnvGuard(Option<String>);

    impl HomeEnvGuard {
        fn capture() -> Self {
            Self(std::env::var("HOME").ok())
        }
    }

    impl Drop for HomeEnvGuard {
        fn drop(&mut self) {
            match &self.0 {
                Some(value) => std::env::set_var("HOME", value),
                None => std::env::remove_var("HOME"),
            }
        }
    }

    #[tokio::test]
    async fn tilde_paths_are_expanded_consistently_across_rpc_commands() {
        let home = tempfile::tempdir().unwrap();
        let _home_guard = HomeEnvGuard::capture();
        std::env::set_var("HOME", home.path());
        let logs = home.path().join("logs");
        let exports = home.path().join("exports");
        std::fs::create_dir_all(&logs).unwrap();
        std::fs::create_dir_all(&exports).unwrap();
        std::fs::write(logs.join("app.log"), "hello tilde\nsecond line\n").unwrap();

        let state = Arc::new(AppState::new());
        let mut policy = crate::access::AccessPolicy::default();
        policy.allowed_roots = vec![std::fs::canonicalize(home.path()).unwrap()];
        state.set_access_policy(policy);
        let host = WorkspaceHost::spawn(state);

        let (_, listed) = host
            .execute(
                "tilde-list",
                None,
                RpcCommand::ListDirectory {
                    path: "~/logs".into(),
                },
                None,
            )
            .await
            .unwrap();
        match listed {
            RpcResult::DirectoryEntries { entries } => assert!(entries.iter().any(|e| e.name == "app.log")),
            other => panic!("unexpected directory entries: {other:?}"),
        }

        let (_, opened) = host
            .execute(
                "tilde-open",
                None,
                RpcCommand::OpenFile {
                    file_id: "tilde".into(),
                    path: "~/logs/app.log".into(),
                    encoding: None,
                },
                None,
            )
            .await
            .unwrap();
        assert!(
            matches!(opened, RpcResult::FileInfo { .. }),
            "OpenFile 应展开 ~ 后打开文件: {opened:?}"
        );

        let (_, found) = host
            .execute(
                "tilde-search",
                None,
                RpcCommand::SearchWorkspace {
                    root: "~/logs".into(),
                    query: "hello".into(),
                    regex: false,
                    case_sensitive: false,
                    whole_word: false,
                    max_results: 10,
                },
                None,
            )
            .await
            .unwrap();
        match found {
            RpcResult::WorkspaceSearch { result } => {
                assert_eq!(result.total, 1, "SearchWorkspace 应展开 ~: {:?}", result.files);
                assert_eq!(
                    result.root.as_deref(),
                    Some(home.path().join("logs").to_string_lossy().as_ref())
                );
            }
            other => panic!("unexpected workspace search result: {other:?}"),
        }

        let (_, exported) = host
            .execute(
                "tilde-export",
                None,
                RpcCommand::ExportLogs {
                    file_id: "tilde".into(),
                    output_path: "~/exports/out.txt".into(),
                    format: ProtoExportFormat::Txt,
                    include_line_numbers: false,
                },
                None,
            )
            .await
            .unwrap();
        match exported {
            RpcResult::ExportLogs { success, path } => {
                assert!(success, "ExportLogs 应成功写入展开后的 ~ 路径");
                assert_eq!(
                    std::fs::read_to_string(exports.join("out.txt")).unwrap(),
                    "hello tilde\nsecond line\n"
                );
                assert_eq!(
                    path.as_deref(),
                    Some(home.path().join("exports/out.txt").to_string_lossy().as_ref())
                );
            }
            other => panic!("unexpected export result: {other:?}"),
        }

        let (_, put) = host
            .execute(
                "tilde-put",
                None,
                RpcCommand::PutWorkspaceState {
                    folder_path: Some("~/logs".into()),
                    key: "last".into(),
                    value: "app.log".into(),
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(put, RpcResult::Ack { ok: true }));
        assert!(
            logs.join(".loglayer").join("workspace.json").is_file(),
            "工作区文档必须写入展开后的 ~ 目录"
        );
        let (_, fetched) = host
            .execute(
                "tilde-get",
                None,
                RpcCommand::GetWorkspaceState {
                    key: "last".into(),
                    folder_path: Some("~/logs".into()),
                },
                None,
            )
            .await
            .unwrap();
        match fetched {
            RpcResult::WorkspaceValue { value } => assert_eq!(value.as_deref(), Some("app.log")),
            other => panic!("unexpected workspace value: {other:?}"),
        }

        host.execute(
            "tilde-cli",
            None,
            RpcCommand::CliOpenPaths {
                paths: vec!["~/logs/app.log".into()],
            },
            None,
        )
        .await
        .unwrap();
        let (_, ready) = host
            .execute("tilde-ready", None, RpcCommand::Ready, None)
            .await
            .unwrap();
        match ready {
            RpcResult::Ready { results } => {
                assert_eq!(results.len(), 1);
                assert!(results[0].ok, "Ready 应展开 CLI ~ 路径: {results:?}");
                assert_eq!(
                    results[0].path,
                    home.path().join("logs/app.log").to_string_lossy()
                );
            }
            other => panic!("unexpected ready result: {other:?}"),
        }
    }

    #[tokio::test]
    async fn bookmark_index_visibility_and_validation_hide_dirty_entries() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_string_lossy().to_string();
        let path = dir.path().join("app.log");
        std::fs::write(&path, "one\ntwo\nthree\n").unwrap();
        let state = Arc::new(AppState::new());
        assert!(state.put_workspace_state(
            Some(&root),
            "bookmarks.app.log",
            r#"{"-1":"bad","1":"ok","99":"dirty"}"#,
        ));
        let host = WorkspaceHost::spawn(state.clone());
        let (_, opened) = host
            .execute(
                "bm-open",
                None,
                RpcCommand::OpenFile {
                    file_id: "bm".into(),
                    path: path.to_string_lossy().to_string(),
                    encoding: None,
                },
                None,
            )
            .await
            .unwrap();
        match opened {
            RpcResult::FileInfo { file } => {
                assert_eq!(
                    file.bookmarks.len(),
                    1,
                    "恢复的越界书签不得出现在文件快照/书签列表: {:?}",
                    file.bookmarks
                );
                assert_eq!(file.bookmarks[0].line_index, 1);
                assert_eq!(file.bookmarks[0].comment, "ok");
            }
            other => panic!("unexpected open result: {other:?}"),
        }

        let (_, updated) = host
            .execute(
                "bm-comment",
                None,
                RpcCommand::UpdateBookmarkComment {
                    file_id: "bm".into(),
                    line_index: 99,
                    comment: "hacked".into(),
                },
                None,
            )
            .await
            .unwrap();
        match updated {
            RpcResult::Bookmarks { bookmarks } => {
                assert_eq!(bookmarks.len(), 1);
                assert_eq!(bookmarks[0].line_index, 1);
                assert_eq!(bookmarks[0].comment, "ok");
            }
            other => panic!("unexpected bookmark update result: {other:?}"),
        }
        let stored = state.get_workspace_state("bookmarks.app.log", Some(&root));
        let parsed: serde_json::Value = serde_json::from_str(&stored).unwrap();
        assert_eq!(parsed["99"], "dirty", "越界书签的注释更新必须被忽略");
        assert_ne!(parsed["99"], "hacked");

        let (_, toggled) = host
            .execute(
                "bm-toggle-invalid",
                None,
                RpcCommand::ToggleBookmark {
                    file_id: "bm".into(),
                    line_index: 99,
                },
                None,
            )
            .await
            .unwrap();
        match toggled {
            RpcResult::Bookmarks { bookmarks } => {
                assert_eq!(bookmarks.len(), 1);
                assert_eq!(bookmarks[0].line_index, 1);
            }
            other => panic!("unexpected bookmark toggle result: {other:?}"),
        }

        let empty_path = dir.path().join("empty.log");
        std::fs::write(&empty_path, "").unwrap();
        host.execute(
            "bm-empty-open",
            None,
            RpcCommand::OpenFile {
                file_id: "empty".into(),
                path: empty_path.to_string_lossy().to_string(),
                encoding: None,
            },
            None,
        )
        .await
        .unwrap();
        let (_, toggled_empty) = host
            .execute(
                "bm-empty-toggle",
                None,
                RpcCommand::ToggleBookmark {
                    file_id: "empty".into(),
                    line_index: 0,
                },
                None,
            )
            .await
            .unwrap();
        match toggled_empty {
            RpcResult::Bookmarks { bookmarks } => {
                assert!(bookmarks.is_empty(), "空文件不得接受书签: {:?}", bookmarks);
            }
            other => panic!("unexpected empty bookmark result: {other:?}"),
        }
    }

    #[tokio::test]
    async fn bookmark_restore_normalizes_non_string_comments_to_empty() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_string_lossy().to_string();
        let path = dir.path().join("app.log");
        std::fs::write(&path, "one\ntwo\nthree\n").unwrap();
        let state = Arc::new(AppState::new());
        assert!(state.put_workspace_state(
            Some(&root),
            "bookmarks.app.log",
            r#"{"0":null,"1":"keep","2":42}"#,
        ));
        let host = WorkspaceHost::spawn(state);
        open_via_host(&host, "f", path.to_str().unwrap()).await;
        let bookmarks = bookmarks_via_host(&host).await;
        let comments: Vec<(u64, &str)> = bookmarks
            .iter()
            .map(|entry| (entry.line_index, entry.comment.as_str()))
            .collect();
        assert_eq!(
            comments,
            vec![(0, ""), (1, "keep"), (2, "")],
            "恢复书签时非字符串注释必须归一为空字符串，字符串注释保留，不能丢弃整条书签"
        );
    }

    #[tokio::test]
    async fn cli_paths_outside_allowed_roots_are_skipped_by_ready() {
        let allowed = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let allowed_file = allowed.path().join("app.log");
        let outside_file = outside.path().join("secret.log");
        std::fs::write(&allowed_file, "allowed line\n").unwrap();
        std::fs::write(&outside_file, "outside secret\n").unwrap();

        let state = Arc::new(AppState::new());
        let mut policy = crate::access::AccessPolicy::default();
        policy.allowed_roots = vec![std::fs::canonicalize(allowed.path()).unwrap()];
        state.set_access_policy(policy);
        let host = WorkspaceHost::spawn(state.clone());
        host.execute(
            "cli-paths",
            None,
            RpcCommand::CliOpenPaths {
                paths: vec![
                    allowed_file.to_string_lossy().to_string(),
                    outside_file.to_string_lossy().to_string(),
                    outside.path().to_string_lossy().to_string(),
                ],
            },
            None,
        )
        .await
        .unwrap();
        let (_, ready) = host
            .execute("cli-ready", None, RpcCommand::Ready, None)
            .await
            .unwrap();
        match ready {
            RpcResult::Ready { results } => {
                assert_eq!(results.len(), 3);
                assert!(results[0].ok, "白名单内文件应正常打开: {results:?}");
                assert!(!results[1].ok, "白名单外文件必须跳过: {results:?}");
                assert!(!results[2].ok, "白名单外目录必须跳过: {results:?}");
            }
            other => panic!("unexpected ready result: {other:?}"),
        }
        let snapshot = host.snapshot().await.unwrap();
        assert_eq!(snapshot.open_files.len(), 1, "仅白名单内文件可打开");
        assert_eq!(snapshot.open_files[0].name, "app.log");
        assert_ne!(
            state.current_workspace_dir().as_deref(),
            Some(outside.path()),
            "白名单外目录不得切换工作区"
        );
        assert_eq!(
            state.current_workspace_dir().as_deref(),
            Some(allowed.path()),
            "打开白名单内文件后工作区应为其父目录"
        );
    }


    #[tokio::test]
    async fn export_logs_rejects_overwriting_opened_source_file() {
        let dir = tempfile::tempdir().unwrap();
        let source_path = dir.path().join("app.log");
        let original = "alpha\nbeta\n";
        std::fs::write(&source_path, original).unwrap();
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        open_via_host(&host, "f", source_path.to_str().unwrap()).await;

        let error = host
            .execute(
                "export-self",
                None,
                RpcCommand::ExportLogs {
                    file_id: "f".into(),
                    output_path: source_path.to_string_lossy().to_string(),
                    format: ProtoExportFormat::Txt,
                    include_line_numbers: true,
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(
            error.code,
            RpcErrorCode::InvalidInput,
            "导出不得覆盖当前打开日志源文件: {error:?}"
        );
        assert_eq!(
            std::fs::read_to_string(&source_path).unwrap(),
            original,
            "拒绝导出后源日志内容必须保持不变"
        );

        // 同目录下的等价路径（含 ./）必须识别为同一源文件。
        let alias_path = dir.path().join(".").join("app.log");
        let error = host
            .execute(
                "export-self-alias",
                None,
                RpcCommand::ExportLogs {
                    file_id: "f".into(),
                    output_path: alias_path.to_string_lossy().to_string(),
                    format: ProtoExportFormat::Json,
                    include_line_numbers: false,
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(error.code, RpcErrorCode::InvalidInput);
        assert_eq!(std::fs::read_to_string(&source_path).unwrap(), original);

        #[cfg(unix)]
        {
            let symlink_path = dir.path().join("link.log");
            std::os::unix::fs::symlink(&source_path, &symlink_path).unwrap();
            let error = host
                .execute(
                    "export-self-symlink",
                    None,
                    RpcCommand::ExportLogs {
                        file_id: "f".into(),
                        output_path: symlink_path.to_string_lossy().to_string(),
                        format: ProtoExportFormat::Csv,
                        include_line_numbers: true,
                    },
                    None,
                )
                .await
                .unwrap_err();
            assert_eq!(error.code, RpcErrorCode::InvalidInput);
            assert_eq!(std::fs::read_to_string(&source_path).unwrap(), original);
        }
    }

    #[tokio::test]
    async fn export_logs_rejects_overwriting_any_opened_source_file() {
        let dir = tempfile::tempdir().unwrap();
        let source_a = dir.path().join("a.log");
        let source_b = dir.path().join("b.log");
        std::fs::write(&source_a, "alpha\nbeta\n").unwrap();
        std::fs::write(&source_b, "gamma\ndelta\n").unwrap();
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        open_via_host(&host, "a", source_a.to_str().unwrap()).await;
        open_via_host(&host, "b", source_b.to_str().unwrap()).await;

        // 导出目标指向“其他已打开会话”的源文件：截断会使该会话只读 mmap 触发 SIGBUS，
        // 因此必须与当前会话源文件同等拒绝。
        let error = host
            .execute(
                "export-other-session",
                None,
                RpcCommand::ExportLogs {
                    file_id: "a".into(),
                    output_path: source_b.to_string_lossy().to_string(),
                    format: ProtoExportFormat::Txt,
                    include_line_numbers: true,
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(
            error.code,
            RpcErrorCode::InvalidInput,
            "导出不得覆盖其他已打开日志源文件: {error:?}"
        );
        assert_eq!(
            std::fs::read_to_string(&source_b).unwrap(),
            "gamma\ndelta\n",
            "拒绝导出后其他会话源日志内容必须保持不变"
        );

        // 别名路径（./）与指向其他打开源的符号链接同样必须拒绝。
        let alias_path = dir.path().join(".").join("b.log");
        let error = host
            .execute(
                "export-other-alias",
                None,
                RpcCommand::ExportLogs {
                    file_id: "a".into(),
                    output_path: alias_path.to_string_lossy().to_string(),
                    format: ProtoExportFormat::Json,
                    include_line_numbers: false,
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(error.code, RpcErrorCode::InvalidInput);

        #[cfg(unix)]
        {
            let link_path = dir.path().join("b-link.log");
            std::os::unix::fs::symlink(&source_b, &link_path).unwrap();
            let error = host
                .execute(
                    "export-other-symlink",
                    None,
                    RpcCommand::ExportLogs {
                        file_id: "a".into(),
                        output_path: link_path.to_string_lossy().to_string(),
                        format: ProtoExportFormat::Csv,
                        include_line_numbers: true,
                    },
                    None,
                )
                .await
                .unwrap_err();
            assert_eq!(error.code, RpcErrorCode::InvalidInput);
        }

        // 其他会话未被破坏，仍可正常读取窗口。
        let (_, read) = host
            .execute(
                "read-b-after-export",
                None,
                RpcCommand::ReadVisibleLines {
                    file_id: "b".into(),
                    start_line: 0,
                    count: 10,
                    session_id: None,
                    revision: None,
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(read, RpcResult::VisibleLines { .. }));
    }

    #[tokio::test]
    async fn export_logs_applies_spec_line_limit() {
        let total = 100_001usize;
        let content = "x\n".repeat(total);
        let file = temp_log(&content);
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;
        let out_dir = tempfile::tempdir().unwrap();
        let out_path = out_dir.path().join("out.txt");
        let (_, result) = host
            .execute(
                "export-limit",
                None,
                RpcCommand::ExportLogs {
                    file_id: "f".into(),
                    output_path: out_path.to_string_lossy().to_string(),
                    format: ProtoExportFormat::Txt,
                    include_line_numbers: false,
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(result, RpcResult::ExportLogs { success: true, .. }));
        let exported = std::fs::read_to_string(&out_path).unwrap();
        assert_eq!(
            exported.lines().count(),
            100_000,
            "export_logs 必须与规范一致只导出前 100000 行"
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn export_rejects_stale_source_after_external_replacement() {
        let dir = tempfile::tempdir().unwrap();
        let source_path = dir.path().join("app.log");
        let original = "alpha\nbeta\n";
        std::fs::write(&source_path, original).unwrap();
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        open_via_host(&host, "f", source_path.to_str().unwrap()).await;

        // 外部轮转替换：路径指向新文件，会话 mmap/索引仍是旧版本。
        let replacement = dir.path().join("app.log.new");
        std::fs::write(&replacement, "changed\ncontent\nextra\n").unwrap();
        std::fs::rename(&replacement, &source_path).unwrap();

        let error = host
            .execute(
                "export-stale",
                None,
                RpcCommand::ExportVisibleContent {
                    file_id: "f".into(),
                    format: ProtoExportFormat::Txt,
                    include_line_numbers: true,
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(
            error.code,
            RpcErrorCode::Unavailable,
            "导出前源文件已变化必须返回 unavailable: {error:?}"
        );
        assert_eq!(error.message, "file_view_unavailable");

        let out_path = dir.path().join("out.txt");
        let error = host
            .execute(
                "export-logs-stale",
                None,
                RpcCommand::ExportLogs {
                    file_id: "f".into(),
                    output_path: out_path.to_string_lossy().to_string(),
                    format: ProtoExportFormat::Txt,
                    include_line_numbers: false,
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(error.code, RpcErrorCode::Unavailable);
        assert!(
            !out_path.exists(),
            "源文件已变化时 export_logs 不得创建/写入输出文件"
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn export_rejects_same_size_in_place_rewrite() {
        let dir = tempfile::tempdir().unwrap();
        let source_path = dir.path().join("app.log");
        std::fs::write(&source_path, "alpha\nbeta\n").unwrap();
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        open_via_host(&host, "f", source_path.to_str().unwrap()).await;

        // 同 inode 同大小原地改写：旧索引仍按旧偏移切分新映射内容，不得输出混合/陈旧视图。
        std::fs::write(&source_path, "ALPHA\nBETA\n").unwrap();
        let error = host
            .execute(
                "export-rewrite",
                None,
                RpcCommand::ExportVisibleContent {
                    file_id: "f".into(),
                    format: ProtoExportFormat::Txt,
                    include_line_numbers: true,
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(error.code, RpcErrorCode::Unavailable, "{error:?}");
        assert_eq!(error.message, "file_view_unavailable");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn hot_read_paths_reject_same_size_in_place_rewrite_before_watch_refresh() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.log");
        std::fs::write(&path, "alpha\nbeta\ngamma\n").unwrap();
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        open_via_host(&host, "f", path.to_str().unwrap()).await;
        // 建立可返回行的有效搜索匹配（旧视图匹配 alpha；改写后同一物理行字节变为 ALPHA）。
        host.execute(
            "hot-view",
            None,
            view_layers(
                vec![],
                Some(SearchConfigDto {
                    query: "alpha".into(),
                    regex: false,
                    case_sensitive: false,
                    whole_word: false,
                    mode: SearchMode::Highlight,
                    include_hidden: false,
                }),
            ),
            None,
        )
        .await
        .unwrap();
        // 预热级别统计缓存，验证缓存命中路径同样受源基线栅栏保护。
        host.execute(
            "hot-stats-warm",
            None,
            RpcCommand::GetLogLevelStats { file_id: "f".into() },
            None,
        )
        .await
        .unwrap();

        // 同 inode 同大小原地改写：会话旧索引/旧匹配仍映射到新字节，读路径必须拒绝混合视图。
        std::fs::write(&path, "ALPHA\nBETA\ngamma\n").unwrap();

        let visible = host
            .execute(
                "hot-visible-stale",
                None,
                RpcCommand::ReadVisibleLines {
                    file_id: "f".into(),
                    start_line: 0,
                    count: 10,
                    session_id: None,
                    revision: None,
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(visible.code, RpcErrorCode::Stale, "read_visible_lines: {visible:?}");

        let display = host
            .execute(
                "hot-display-stale",
                None,
                RpcCommand::ReadDisplayRows {
                    file_id: "f".into(),
                    start_row: 0,
                    count: 10,
                    session_id: None,
                    revision: None,
                    layout_revision: None,
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(display.code, RpcErrorCode::Stale, "read_display_rows: {display:?}");

        let lines = host
            .execute(
                "hot-indices-stale",
                None,
                RpcCommand::GetLinesByIndices {
                    file_id: "f".into(),
                    indices: vec![0, 1],
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(lines.code, RpcErrorCode::Stale, "get_lines_by_indices: {lines:?}");

        let page = host
            .execute(
                "hot-search-page-stale",
                None,
                RpcCommand::GetSearchResultsPage {
                    file_id: "f".into(),
                    start_rank: 0,
                    count: 10,
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(page.code, RpcErrorCode::Stale, "get_search_results_page: {page:?}");

        let stats = host
            .execute(
                "hot-stats-stale",
                None,
                RpcCommand::GetLogLevelStats { file_id: "f".into() },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(stats.code, RpcErrorCode::Stale, "get_log_level_stats: {stats:?}");

        // 监视刷新提交新版本后，读路径恢复并返回新内容。
        let (_, watch) = host
            .execute(
                "hot-watch-refresh",
                None,
                RpcCommand::CheckFileWatch { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        match watch {
            RpcResult::FileWatch { status } => assert_eq!(status.state, WatchState::Ready),
            other => panic!("unexpected watch result: {other:?}"),
        }
        let (_, refreshed) = host
            .execute(
                "hot-visible-refreshed",
                None,
                RpcCommand::ReadVisibleLines {
                    file_id: "f".into(),
                    start_line: 0,
                    count: 10,
                    session_id: None,
                    revision: None,
                },
                None,
            )
            .await
            .unwrap();
        match refreshed {
            RpcResult::VisibleLines { lines } => {
                let contents: Vec<&str> = lines
                    .rows
                    .iter()
                    .flatten()
                    .map(|row| row.content.as_str())
                    .collect();
                assert_eq!(contents, vec!["ALPHA", "BETA", "gamma"]);
            }
            other => panic!("unexpected visible lines result: {other:?}"),
        }
        let (_, stats_after) = host
            .execute(
                "hot-stats-refreshed",
                None,
                RpcCommand::GetLogLevelStats { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(stats_after, RpcResult::LogLevelStats { .. }));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn hot_read_paths_reject_external_replacement_before_watch_refresh() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.log");
        std::fs::write(&path, "alpha\nbeta\n").unwrap();
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        open_via_host(&host, "f", path.to_str().unwrap()).await;

        // 外部轮转替换：路径指向新 inode，旧会话快照不得继续作为当前视图内容返回。
        let replacement = dir.path().join("app.log.new");
        std::fs::write(&replacement, "changed\ncontent\nextra\n").unwrap();
        std::fs::rename(&replacement, &path).unwrap();

        let visible = host
            .execute(
                "hot-replaced-visible",
                None,
                RpcCommand::ReadVisibleLines {
                    file_id: "f".into(),
                    start_line: 0,
                    count: 10,
                    session_id: None,
                    revision: None,
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(visible.code, RpcErrorCode::Stale, "{visible:?}");
        let display = host
            .execute(
                "hot-replaced-display",
                None,
                RpcCommand::ReadDisplayRows {
                    file_id: "f".into(),
                    start_row: 0,
                    count: 10,
                    session_id: None,
                    revision: None,
                    layout_revision: None,
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(display.code, RpcErrorCode::Stale, "{display:?}");

        let (_, watch) = host
            .execute(
                "hot-replaced-watch",
                None,
                RpcCommand::CheckFileWatch { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        match watch {
            RpcResult::FileWatch { status } => assert_eq!(status.state, WatchState::Ready),
            other => panic!("unexpected watch result: {other:?}"),
        }
        let (_, fresh) = host
            .execute(
                "hot-replaced-read",
                None,
                RpcCommand::GetLinesByIndices {
                    file_id: "f".into(),
                    indices: vec![0],
                },
                None,
            )
            .await
            .unwrap();
        match fresh {
            RpcResult::LinesByIndices { rows } => {
                assert_eq!(rows.len(), 1);
                assert_eq!(rows[0].text, "changed");
            }
            other => panic!("unexpected lines result: {other:?}"),
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn coordinate_and_display_commands_reject_stale_source_before_watch_refresh() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.log");
        std::fs::write(&path, "alpha\nbeta\ngamma\n").unwrap();
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        open_via_host(&host, "f", path.to_str().unwrap()).await;
        host.execute(
            "coord-view",
            None,
            view_layers(
                vec![],
                Some(SearchConfigDto {
                    query: "alpha".into(),
                    regex: false,
                    case_sensitive: true,
                    whole_word: false,
                    mode: SearchMode::Highlight,
                    include_hidden: false,
                }),
            ),
            None,
        )
        .await
        .unwrap();

        // 改写前索引/rank/显示坐标命令基于当前源版本正常返回。
        let (_, physical_before) = host
            .execute(
                "coord-physical-before",
                None,
                RpcCommand::GetSearchMatchPhysical {
                    file_id: "f".into(),
                    rank: 0,
                },
                None,
            )
            .await
            .unwrap();
        assert!(
            matches!(
                physical_before,
                RpcResult::SearchMatchPhysical { physical_index: 0 }
            ),
            "改写前 rank 0 应映射到第 0 行: {physical_before:?}"
        );
        let (_, range_before) = host
            .execute(
                "coord-range-before",
                None,
                RpcCommand::GetSearchMatchesRange {
                    file_id: "f".into(),
                    start_rank: 0,
                    count: 10,
                },
                None,
            )
            .await
            .unwrap();
        assert!(
            matches!(range_before, RpcResult::SearchRanks { ref ranks } if ranks == &vec![0]),
            "改写前匹配范围为 [0]: {range_before:?}"
        );
        let (_, reveal_before) = host
            .execute(
                "coord-reveal-before",
                None,
                RpcCommand::RevealPhysicalLine {
                    file_id: "f".into(),
                    physical_index: 0,
                },
                None,
            )
            .await
            .unwrap();
        assert!(
            matches!(reveal_before, RpcResult::RevealLine { display_index: 0, .. }),
            "改写前定位物理行 0 应返回显示行 0: {reveal_before:?}"
        );

        // 同大小原地改写使搜索命中从物理行 0 移到物理行 2。
        std::fs::write(&path, "BETA\ngamma\nalpha\n").unwrap();

        // 所有派生坐标/rank 与折叠显示命令必须与热路径读取共享源基线栅栏，
        // 刷新前返回可静默丢弃的 stale，而不是继续返回旧视图坐标或修改旧显示布局。
        let stale_commands = vec![
            (
                "coord-match-index-stale",
                RpcCommand::GetSearchMatchIndex {
                    file_id: "f".into(),
                    rank: 0,
                },
            ),
            (
                "coord-match-physical-stale",
                RpcCommand::GetSearchMatchPhysical {
                    file_id: "f".into(),
                    rank: 0,
                },
            ),
            (
                "coord-nearest-rank-stale",
                RpcCommand::GetNearestSearchRank {
                    file_id: "f".into(),
                    current_index: 0,
                    direction: loglayer_protocol::NavigationDirection::Next,
                },
            ),
            (
                "coord-nearest-rank-physical-stale",
                RpcCommand::GetNearestSearchRankAtPhysical {
                    file_id: "f".into(),
                    physical_index: 0,
                    direction: loglayer_protocol::NavigationDirection::Next,
                },
            ),
            (
                "coord-range-stale",
                RpcCommand::GetSearchMatchesRange {
                    file_id: "f".into(),
                    start_rank: 0,
                    count: 10,
                },
            ),
            (
                "coord-p2v-stale",
                RpcCommand::PhysicalToVisualIndex {
                    file_id: "f".into(),
                    physical_index: 2,
                },
            ),
            (
                "coord-v2p-stale",
                RpcCommand::VisualToPhysicalIndex {
                    file_id: "f".into(),
                    visual_index: 0,
                },
            ),
            (
                "coord-reveal-stale",
                RpcCommand::RevealPhysicalLine {
                    file_id: "f".into(),
                    physical_index: 0,
                },
            ),
            (
                "coord-expand-stale",
                RpcCommand::SetHiddenRunExpanded {
                    file_id: "f".into(),
                    run_start: 1,
                    expanded: true,
                },
            ),
            (
                "coord-collapse-stale",
                RpcCommand::CollapseAllHiddenRuns { file_id: "f".into() },
            ),
        ];
        for (id, command) in stale_commands {
            let error = host
                .execute(id, None, command, None)
                .await
                .unwrap_err();
            assert_eq!(error.code, RpcErrorCode::Stale, "{id}: {error:?}");
            assert_eq!(
                error.context.get("reason").map(String::as_str),
                Some(FILE_VIEW_UNAVAILABLE),
                "{id}: 应携带 file_view_unavailable 原因"
            );
        }

        // 监视刷新提交新源版本后，搜索/坐标/显示命令恢复并反映新内容。
        host.execute(
            "coord-watch-refresh",
            None,
            RpcCommand::CheckFileWatch { file_id: "f".into() },
            None,
        )
        .await
        .unwrap();
        let (_, physical_after) = host
            .execute(
                "coord-physical-after",
                None,
                RpcCommand::GetSearchMatchPhysical {
                    file_id: "f".into(),
                    rank: 0,
                },
                None,
            )
            .await
            .unwrap();
        assert!(
            matches!(
                physical_after,
                RpcResult::SearchMatchPhysical { physical_index: 2 }
            ),
            "刷新后 rank 0 应映射到新命中的第 2 行: {physical_after:?}"
        );
        let (_, range_after) = host
            .execute(
                "coord-range-after",
                None,
                RpcCommand::GetSearchMatchesRange {
                    file_id: "f".into(),
                    start_rank: 0,
                    count: 10,
                },
                None,
            )
            .await
            .unwrap();
        assert!(
            matches!(range_after, RpcResult::SearchRanks { ref ranks } if ranks == &vec![2]),
            "刷新后匹配范围应为 [2]: {range_after:?}"
        );
        let (_, index_after) = host
            .execute(
                "coord-index-after",
                None,
                RpcCommand::GetSearchMatchIndex {
                    file_id: "f".into(),
                    rank: 0,
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(
            index_after,
            RpcResult::SearchMatchIndex { visual_index: 2 }
        ));
        let (_, v2p_after) = host
            .execute(
                "coord-v2p-after",
                None,
                RpcCommand::VisualToPhysicalIndex {
                    file_id: "f".into(),
                    visual_index: 2,
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(
            v2p_after,
            RpcResult::PhysicalIndex { physical_index: 2 }
        ));
        let (_, reveal_after) = host
            .execute(
                "coord-reveal-after",
                None,
                RpcCommand::RevealPhysicalLine {
                    file_id: "f".into(),
                    physical_index: 2,
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(
            reveal_after,
            RpcResult::RevealLine { display_index: 2, .. }
        ));
    }

    #[tokio::test]
    async fn hot_read_paths_keep_serving_safe_append_prefix_before_watch_refresh() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.log");
        std::fs::write(&path, "alpha\nbeta\n").unwrap();
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        open_via_host(&host, "f", path.to_str().unwrap()).await;
        host.execute(
            "hot-append-view",
            None,
            view_layers(
                vec![],
                Some(SearchConfigDto {
                    query: "alpha".into(),
                    regex: false,
                    case_sensitive: true,
                    whole_word: false,
                    mode: SearchMode::Highlight,
                    include_hidden: false,
                }),
            ),
            None,
        )
        .await
        .unwrap();

        // 仅尾部追加：旧前缀未改写，旧快照仍是新文件的一致前缀，读路径可在刷新前继续服务旧版本。
        std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap()
            .write_all(b"alpha\n")
            .unwrap();

        let (_, range_before) = host
            .execute(
                "hot-append-range-before",
                None,
                RpcCommand::GetSearchMatchesRange {
                    file_id: "f".into(),
                    start_rank: 0,
                    count: 10,
                },
                None,
            )
            .await
            .unwrap();
        assert!(
            matches!(range_before, RpcResult::SearchRanks { ref ranks } if ranks == &vec![0]),
            "安全追加刷新前 rank/索引命令继续基于旧快照服务（不含新增匹配行）: {range_before:?}"
        );

        let (_, visible) = host
            .execute(
                "hot-append-visible",
                None,
                RpcCommand::ReadVisibleLines {
                    file_id: "f".into(),
                    start_line: 0,
                    count: 10,
                    session_id: None,
                    revision: None,
                },
                None,
            )
            .await
            .unwrap();
        match visible {
            RpcResult::VisibleLines { lines } => {
                let contents: Vec<&str> = lines
                    .rows
                    .iter()
                    .flatten()
                    .map(|row| row.content.as_str())
                    .collect();
                assert_eq!(contents, vec!["alpha", "beta"]);
            }
            other => panic!("unexpected visible lines result: {other:?}"),
        }
        let display = display_rows_via_host(&host, 0, 10, None).await.unwrap();
        assert_eq!(display.rows.len(), 2);
        match display.rows[0].as_ref().unwrap() {
            loglayer_protocol::DisplayRow::Line { content, .. } => assert_eq!(content, "alpha"),
            other => panic!("unexpected display row: {other:?}"),
        }

        let (_, watch) = host
            .execute(
                "hot-append-watch",
                None,
                RpcCommand::CheckFileWatch { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        match watch {
            RpcResult::FileWatch { status } => {
                assert_eq!(status.state, WatchState::Ready);
                assert_eq!(status.raw_line_count, 3);
            }
            other => panic!("unexpected watch result: {other:?}"),
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn plan_view_decorations_and_bookmarks_reject_stale_source_before_watch_refresh() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.log");
        std::fs::write(&path, "alpha\nbeta\n").unwrap();
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        open_via_host(&host, "f", path.to_str().unwrap()).await;

        host.execute(
            "stale-view-initial",
            None,
            view_layers(vec![layer_filter("alpha")], None),
            None,
        )
        .await
        .unwrap();
        host.execute(
            "stale-bookmark-initial",
            None,
            RpcCommand::ToggleBookmark {
                file_id: "f".into(),
                line_index: 0,
            },
            None,
        )
        .await
        .unwrap();

        // 同 inode 同大小原地改写：旧索引下的计划计算/锚点解析不得基于新字节提交。
        std::fs::write(&path, "ALPHA\nBETA\n").unwrap();

        let view_err = host
            .execute(
                "stale-view",
                None,
                view_layers(vec![layer_filter("ALPHA")], None),
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(view_err.code, RpcErrorCode::Stale, "apply_view: {view_err:?}");
        assert_eq!(
            view_err.context.get("reason").map(String::as_str),
            Some(FILE_VIEW_UNAVAILABLE)
        );

        // 命中旧计划缓存键（filter alpha 在改写前已缓存）同样不得绕过基线栅栏返回陈旧计划。
        let cached_err = host
            .execute(
                "stale-view-cached",
                None,
                view_layers(vec![layer_filter("alpha")], None),
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(
            cached_err.code,
            RpcErrorCode::Stale,
            "apply_view cached: {cached_err:?}"
        );

        let search_err = host
            .execute(
                "stale-search",
                None,
                RpcCommand::Search {
                    file_id: "f".into(),
                    query: "ALPHA".into(),
                    regex: false,
                    case_sensitive: false,
                    whole_word: false,
                    mode: SearchMode::Highlight,
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(search_err.code, RpcErrorCode::Stale, "search: {search_err:?}");

        let decorate_err = host
            .execute(
                "stale-decorations",
                None,
                RpcCommand::SetDecorations {
                    file_id: "f".into(),
                    layers: vec![layer_filter("beta")],
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(
            decorate_err.code,
            RpcErrorCode::Stale,
            "set_decorations: {decorate_err:?}"
        );

        let bookmarks_err = host
            .execute(
                "stale-bookmarks",
                None,
                RpcCommand::GetBookmarks { file_id: "f".into() },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(
            bookmarks_err.code,
            RpcErrorCode::Stale,
            "get_bookmarks: {bookmarks_err:?}"
        );

        let nearest_err = host
            .execute(
                "stale-nearest-bookmark",
                None,
                RpcCommand::GetNearestBookmarkIndex {
                    file_id: "f".into(),
                    current_index: 0,
                    direction: NavigationDirection::Next,
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(
            nearest_err.code,
            RpcErrorCode::Stale,
            "get_nearest_bookmark_index: {nearest_err:?}"
        );

        let nearest_physical_err = host
            .execute(
                "stale-nearest-bookmark-physical",
                None,
                RpcCommand::GetNearestBookmarkPhysical {
                    file_id: "f".into(),
                    physical_index: 0,
                    direction: NavigationDirection::Next,
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(
            nearest_physical_err.code,
            RpcErrorCode::Stale,
            "get_nearest_bookmark_physical: {nearest_physical_err:?}"
        );

        let toggle_err = host
            .execute(
                "stale-toggle-bookmark",
                None,
                RpcCommand::ToggleBookmark {
                    file_id: "f".into(),
                    line_index: 1,
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(
            toggle_err.code,
            RpcErrorCode::Stale,
            "toggle_bookmark: {toggle_err:?}"
        );

        let comment_err = host
            .execute(
                "stale-bookmark-comment",
                None,
                RpcCommand::UpdateBookmarkComment {
                    file_id: "f".into(),
                    line_index: 0,
                    comment: "changed".into(),
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(
            comment_err.code,
            RpcErrorCode::Stale,
            "update_bookmark_comment: {comment_err:?}"
        );

        // 监视刷新提交新源版本后，视图/搜索/书签恢复可用，且拒绝期间未污染书签。
        let (_, watch) = host
            .execute(
                "stale-watch-refresh",
                None,
                RpcCommand::CheckFileWatch { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        match watch {
            RpcResult::FileWatch { status } => assert_eq!(status.state, WatchState::Ready),
            other => panic!("unexpected watch result: {other:?}"),
        }

        host.execute(
            "stale-view-refreshed",
            None,
            view_layers(vec![layer_filter("ALPHA")], None),
            None,
        )
        .await
        .unwrap();
        let (_, refreshed) = host
            .execute(
                "stale-visible-refreshed",
                None,
                RpcCommand::ReadVisibleLines {
                    file_id: "f".into(),
                    start_line: 0,
                    count: 10,
                    session_id: None,
                    revision: None,
                },
                None,
            )
            .await
            .unwrap();
        match refreshed {
            RpcResult::VisibleLines { lines } => {
                let contents: Vec<&str> = lines
                    .rows
                    .iter()
                    .flatten()
                    .map(|row| row.content.as_str())
                    .collect();
                assert_eq!(contents, vec!["ALPHA"]);
            }
            other => panic!("unexpected visible lines result: {other:?}"),
        }
        let (_, bookmarks) = host
            .execute(
                "stale-bookmarks-refreshed",
                None,
                RpcCommand::GetBookmarks { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        match bookmarks {
            RpcResult::Bookmarks { bookmarks } => {
                assert_eq!(bookmarks.len(), 1);
                assert_eq!(bookmarks[0].line_index, 0);
                assert_eq!(bookmarks[0].comment, "");
            }
            other => panic!("unexpected bookmarks result: {other:?}"),
        }
    }

    #[tokio::test]
    async fn plan_commands_allow_safe_append_before_watch_refresh() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.log");
        std::fs::write(&path, "alpha\nbeta\n").unwrap();
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        open_via_host(&host, "f", path.to_str().unwrap()).await;

        std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap()
            .write_all(b"gamma\n")
            .unwrap();

        // 纯追加且旧前缀未改写：旧快照仍是新文件的一致前缀，计划/装饰/书签入口可继续服务旧版本。
        host.execute(
            "append-view",
            None,
            view_layers(vec![layer_filter("alpha")], None),
            None,
        )
        .await
        .unwrap();
        host.execute(
            "append-decorations",
            None,
            RpcCommand::SetDecorations {
                file_id: "f".into(),
                layers: vec![layer_filter("alpha")],
            },
            None,
        )
        .await
        .unwrap();
        host.execute(
            "append-bookmark",
            None,
            RpcCommand::ToggleBookmark {
                file_id: "f".into(),
                line_index: 0,
            },
            None,
        )
        .await
        .unwrap();
        let (_, bookmarks) = host
            .execute(
                "append-bookmarks",
                None,
                RpcCommand::GetBookmarks { file_id: "f".into() },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(bookmarks, RpcResult::Bookmarks { .. }));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn get_file_info_and_workspace_snapshot_fence_stale_bookmark_resolution() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.log");
        std::fs::write(&path, "alpha\nbeta\n").unwrap();
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        open_via_host(&host, "f", path.to_str().unwrap()).await;
        host.execute(
            "snapshot-stale-bookmark",
            None,
            RpcCommand::ToggleBookmark {
                file_id: "f".into(),
                line_index: 0,
            },
            None,
        )
        .await
        .unwrap();

        // 纯追加：旧快照仍是新文件的一致前缀，GetFileInfo 继续可用且书签停留在旧行。
        std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap()
            .write_all(b"gamma\n")
            .unwrap();
        let (_, append_info) = host
            .execute(
                "snapshot-info-append",
                None,
                RpcCommand::GetFileInfo {
                    file_id: "f".into(),
                },
                None,
            )
            .await
            .unwrap();
        match append_info {
            RpcResult::FileInfo { file } => {
                assert_eq!(file.line_count, 2);
                assert_eq!(file.bookmarks.len(), 1);
                assert_eq!(file.bookmarks[0].line_index, 0);
            }
            other => panic!("unexpected append file info: {other:?}"),
        }

        // 同 inode 截断重写为更长内容（旧前缀已改写）：书签引文 alpha 在新字节第 1 行，
        // 旧快照只有 2 行，不得在刷新前基于新字节把书签从第 0 行误重定位到第 1 行。
        std::fs::write(&path, "abcd\nalpha\nbeta\n").unwrap();

        let (_, snapshot_result) = host
            .execute("snapshot-stale", None, RpcCommand::GetSnapshot, None)
            .await
            .unwrap();
        let snapshot = match snapshot_result {
            RpcResult::Snapshot { snapshot } => snapshot,
            other => panic!("unexpected snapshot result: {other:?}"),
        };
        let file = snapshot
            .open_files
            .iter()
            .find(|file| file.file_id == "f")
            .expect("snapshot should include open file");
        assert_eq!(file.line_count, 2, "刷新前快照不得混入新行数");
        assert_eq!(file.bookmarks.len(), 1);
        assert_eq!(
            file.bookmarks[0].line_index, 0,
            "陈旧快照不得将书签误重定位到新字节的第 1 行"
        );
        let anchor = file.bookmarks[0]
            .anchor
            .as_ref()
            .expect("应保留持久化锚点元数据");
        assert!(anchor.dangling, "陈旧源下未解析锚点应标记悬空");

        let info_err = host
            .execute(
                "snapshot-info-stale",
                None,
                RpcCommand::GetFileInfo {
                    file_id: "f".into(),
                },
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(info_err.code, RpcErrorCode::Stale, "get_file_info: {info_err:?}");
        assert_eq!(
            info_err.context.get("reason").map(String::as_str),
            Some(FILE_VIEW_UNAVAILABLE)
        );

        // 刷新提交新源版本后，GetFileInfo/快照恢复并按新内容重定位书签。
        let (_, watch) = host
            .execute(
                "snapshot-refresh",
                None,
                RpcCommand::CheckFileWatch {
                    file_id: "f".into(),
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(watch, RpcResult::FileWatch { .. }));
        let (_, refreshed_info) = host
            .execute(
                "snapshot-info-refreshed",
                None,
                RpcCommand::GetFileInfo {
                    file_id: "f".into(),
                },
                None,
            )
            .await
            .unwrap();
        match refreshed_info {
            RpcResult::FileInfo { file } => {
                assert_eq!(file.line_count, 3);
                assert_eq!(file.bookmarks.len(), 1);
                assert_eq!(file.bookmarks[0].line_index, 1);
                assert!(
                    !file.bookmarks[0]
                        .anchor
                        .as_ref()
                        .expect("refreshed anchor")
                        .dangling
                );
            }
            other => panic!("unexpected refreshed file info: {other:?}"),
        }
    }

    async fn display_rows_via_host(
        host: &Arc<WorkspaceHost>,
        start_row: u64,
        count: u64,
        layout_revision: Option<u64>,
    ) -> Result<loglayer_protocol::DisplayRows, RpcError> {
        let (_, result) = host
            .execute(
                "read-display",
                None,
                RpcCommand::ReadDisplayRows {
                    file_id: "f".into(),
                    start_row,
                    count,
                    session_id: None,
                    revision: None,
                    layout_revision,
                },
                None,
            )
            .await?;
        match result {
            RpcResult::DisplayRows { lines } => Ok(lines),
            other => panic!("unexpected result: {other:?}"),
        }
    }

    async fn collapse_all_via_host(
        host: &Arc<WorkspaceHost>,
    ) -> Result<loglayer_protocol::DisplayLayout, RpcError> {
        let (_, result) = host
            .execute(
                "collapse-all",
                None,
                RpcCommand::CollapseAllHiddenRuns { file_id: "f".into() },
                None,
            )
            .await?;
        match result {
            RpcResult::DisplayLayout { layout } => Ok(layout),
            other => panic!("unexpected result: {other:?}"),
        }
    }

    async fn set_expanded_via_host(
        host: &Arc<WorkspaceHost>,
        run_start: u64,
        expanded: bool,
    ) -> Result<loglayer_protocol::DisplayLayout, RpcError> {
        let (_, result) = host
            .execute(
                "set-expanded",
                None,
                RpcCommand::SetHiddenRunExpanded {
                    file_id: "f".into(),
                    run_start,
                    expanded,
                },
                None,
            )
            .await?;
        match result {
            RpcResult::DisplayLayout { layout } => Ok(layout),
            other => panic!("unexpected result: {other:?}"),
        }
    }

    async fn reveal_line_via_host(
        host: &Arc<WorkspaceHost>,
        physical_index: u64,
    ) -> Result<(i64, loglayer_protocol::DisplayLayout), RpcError> {
        let (_, result) = host
            .execute(
                "reveal-line",
                None,
                RpcCommand::RevealPhysicalLine {
                    file_id: "f".into(),
                    physical_index,
                },
                None,
            )
            .await?;
        match result {
            RpcResult::RevealLine {
                display_index,
                layout,
            } => Ok((display_index, layout)),
            other => panic!("unexpected result: {other:?}"),
        }
    }

    #[test]
    fn fold_interaction_commands_are_allowed_in_read_only_mode() {
        assert!(!command_blocked_in_read_only(
            &RpcCommand::SetHiddenRunExpanded {
                file_id: "f".into(),
                run_start: 0,
                expanded: true,
            }
        ));
        assert!(!command_blocked_in_read_only(
            &RpcCommand::RevealPhysicalLine {
                file_id: "f".into(),
                physical_index: 0,
            }
        ));
        assert!(!command_blocked_in_read_only(
            &RpcCommand::CollapseAllHiddenRuns {
                file_id: "f".into(),
            }
        ));
        // 需进入单写者 actor 以串行修改会话临时状态
        assert!(!command_is_read_only(&RpcCommand::SetHiddenRunExpanded {
            file_id: "f".into(),
            run_start: 0,
            expanded: true,
        }));
        assert!(!command_is_read_only(&RpcCommand::RevealPhysicalLine {
            file_id: "f".into(),
            physical_index: 0,
        }));
        assert!(!command_is_read_only(&RpcCommand::CollapseAllHiddenRuns {
            file_id: "f".into(),
        }));
        // 纯读显示窗口走无锁读路径
        assert!(command_is_read_only(&RpcCommand::ReadDisplayRows {
            file_id: "f".into(),
            start_row: 0,
            count: 10,
            session_id: None,
            revision: None,
            layout_revision: None,
        }));
    }

    #[tokio::test]
    async fn display_rows_collapse_expand_and_plan_reset() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file = temp_log("ERROR keep 0\nINFO hidden 1\nINFO hidden 2\nERROR keep 3\nINFO hidden 4\n");
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;
        host.execute(
            "filter",
            None,
            view_layers(vec![layer_filter("ERROR")], None),
            None,
        )
        .await
        .unwrap();

        let snapshot = host.snapshot().await.unwrap();
        let file_snap = &snapshot.open_files[0];
        assert_eq!(file_snap.visible_len, 2);
        assert_eq!(file_snap.display_layout.hidden_run_count, 2);
        assert_eq!(file_snap.display_layout.expanded_run_count, 0);
        assert_eq!(file_snap.display_layout.display_len, 2);

        let lines = display_rows_via_host(&host, 0, 10, None).await.unwrap();
        assert_eq!(lines.rows.len(), 2);
        let first = lines.rows[0].as_ref().unwrap();
        match first {
            loglayer_protocol::DisplayRow::Line {
                index,
                visual_index,
                hidden,
                fold,
                content,
                ..
            } => {
                assert_eq!(*index, 0);
                assert_eq!(*visual_index, Some(0));
                assert!(!*hidden);
                assert_eq!(content, "ERROR keep 0");
                let fold = fold.as_ref().unwrap();
                assert_eq!((fold.run_start, fold.run_len, fold.expanded), (1, 2, false));
            }
            other => panic!("unexpected row: {other:?}"),
        }
        let second = lines.rows[1].as_ref().unwrap();
        assert!(matches!(
            second,
            loglayer_protocol::DisplayRow::Line {
                index: 3,
                visual_index: Some(1),
                fold: Some(loglayer_protocol::FoldInfo { run_start: 4, run_len: 1, expanded: false }),
                ..
            }
        ));

        let before_revision = lines.layout.layout_revision;
        let layout = set_expanded_via_host(&host, 1, true).await.unwrap();
        assert_eq!(layout.display_len, 4);
        assert_eq!(layout.expanded_run_count, 1);
        assert_eq!(layout.hidden_run_count, 2);
        assert!(layout.layout_revision > before_revision);
        // 幂等设置不改变布局修订号
        let same = set_expanded_via_host(&host, 1, true).await.unwrap();
        assert_eq!(same.layout_revision, layout.layout_revision);
        // 快照可见行数与搜索计数不因展开改变
        let expanded_snapshot = host.snapshot().await.unwrap();
        assert_eq!(expanded_snapshot.open_files[0].visible_len, 2);
        assert_eq!(expanded_snapshot.open_files[0].match_count, 0);
        assert_eq!(
            expanded_snapshot.open_files[0].display_layout.display_len,
            4
        );
        // 诊断快照同步携带折叠布局元数据
        let diag = diagnostics_via_host(&host).await;
        let diag_session = diag
            .sessions
            .iter()
            .find(|session| session.file_id == "f")
            .expect("diagnostics session");
        assert_eq!(diag_session.display_layout.expanded_run_count, 1);
        assert_eq!(diag_session.display_layout.display_len, 4);

        let expanded_rows = display_rows_via_host(&host, 0, 10, None).await.unwrap();
        assert_eq!(expanded_rows.rows.len(), 4);
        assert!(matches!(
            expanded_rows.rows[0].as_ref().unwrap(),
            loglayer_protocol::DisplayRow::Line {
                index: 0,
                fold: Some(loglayer_protocol::FoldInfo { run_start: 1, run_len: 2, expanded: true }),
                ..
            }
        ));
        for (offset, expected_content) in ["INFO hidden 1", "INFO hidden 2"].iter().enumerate() {
            match expanded_rows.rows[1 + offset].as_ref().unwrap() {
                loglayer_protocol::DisplayRow::Line {
                    index,
                    visual_index,
                    hidden,
                    fold,
                    content,
                    ..
                } => {
                    assert_eq!(*index, 1 + offset as u64);
                    assert_eq!(*visual_index, None);
                    assert!(*hidden);
                    assert!(fold.is_none());
                    assert_eq!(content, expected_content);
                }
                other => panic!("unexpected row: {other:?}"),
            }
        }

        // 过期布局修订号的读取返回 stale
        let stale = display_rows_via_host(
            &host,
            0,
            10,
            Some(expanded_rows.layout.layout_revision.saturating_sub(1)),
        )
        .await
        .unwrap_err();
        assert_eq!(stale.code, RpcErrorCode::Stale);

        // 非法隐藏段起点返回 InvalidInput 且不破坏当前布局
        let invalid = set_expanded_via_host(&host, 2, true).await.unwrap_err();
        assert_eq!(invalid.code, RpcErrorCode::InvalidInput);
        assert_eq!(
            host.snapshot().await.unwrap().open_files[0]
                .display_layout
                .expanded_run_count,
            1
        );

        // 折叠恢复
        let collapsed = set_expanded_via_host(&host, 1, false).await.unwrap();
        assert_eq!(collapsed.display_len, 2);
        assert_eq!(collapsed.expanded_run_count, 0);

        // 相同视图重复同步（缓存命中同一计划）保留展开状态
        set_expanded_via_host(&host, 1, true).await.unwrap();
        host.execute(
            "filter-same",
            None,
            view_layers(vec![layer_filter("ERROR")], None),
            None,
        )
        .await
        .unwrap();
        let preserved = host.snapshot().await.unwrap();
        assert_eq!(preserved.open_files[0].display_layout.expanded_run_count, 1);
        assert_eq!(preserved.open_files[0].display_layout.display_len, 4);

        // 搜索查询/模式配置变化（可见布局未变）保留展开状态与布局修订号
        let search_keep = SearchConfigDto {
            query: "keep".into(),
            regex: false,
            case_sensitive: false,
            whole_word: false,
            mode: SearchMode::Highlight,
            include_hidden: false,
        };
        let before_search = host.snapshot().await.unwrap().open_files[0]
            .display_layout
            .layout_revision;
        host.execute(
            "search-same-visible",
            None,
            view_layers(vec![layer_filter("ERROR")], Some(search_keep.clone())),
            None,
        )
        .await
        .unwrap();
        let search_preserved = host.snapshot().await.unwrap();
        assert_eq!(
            search_preserved.open_files[0].display_layout.expanded_run_count,
            1
        );
        assert_eq!(
            search_preserved.open_files[0].display_layout.display_len,
            4
        );
        assert_eq!(
            search_preserved.open_files[0].display_layout.layout_revision,
            before_search
        );
        assert_eq!(search_preserved.open_files[0].match_count, 2);

        // 切换 include_hidden 命中计划缓存（不重扫大文件），布局与展开状态保持不变
        let hits_before = diagnostics_via_host(&host)
            .await
            .cache_stats
            .get("search")
            .map(|stats| stats.memory_hit)
            .unwrap_or(0);
        let mut search_include = search_keep.clone();
        search_include.include_hidden = true;
        host.execute(
            "search-toggle-include",
            None,
            view_layers(vec![layer_filter("ERROR")], Some(search_include)),
            None,
        )
        .await
        .unwrap();
        let include_snapshot = host.snapshot().await.unwrap();
        assert_eq!(
            include_snapshot.open_files[0].display_layout.expanded_run_count,
            1
        );
        assert_eq!(
            include_snapshot.open_files[0].display_layout.layout_revision,
            before_search
        );
        assert_eq!(include_snapshot.open_files[0].match_count, 2);
        let hits_after = diagnostics_via_host(&host)
            .await
            .cache_stats
            .get("search")
            .map(|stats| stats.memory_hit)
            .unwrap_or(0);
        assert!(
            hits_after > hits_before,
            "include_hidden 切换应命中计划缓存: before={hits_before} after={hits_after}"
        );

        // 可见集合实际变化的视图才重置展开状态
        host.execute(
            "filter-changed",
            None,
            view_layers(vec![layer_filter("ERROR keep 0")], None),
            None,
        )
        .await
        .unwrap();
        let reset = host.snapshot().await.unwrap();
        assert_eq!(reset.open_files[0].display_layout.expanded_run_count, 0);
        assert_eq!(reset.open_files[0].display_layout.display_len, 1);
    }

    #[tokio::test]
    async fn display_rows_leading_placeholder_all_hidden_and_reveal() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let file = temp_log("a\nb\nc\nd\n");
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;
        host.execute("filter", None, view_layers(vec![layer_filter("d")], None), None)
            .await
            .unwrap();

        let lines = display_rows_via_host(&host, 0, 10, None).await.unwrap();
        assert_eq!(lines.layout.display_len, 2);
        assert_eq!(lines.layout.hidden_run_count, 1);
        assert_eq!(
            lines.rows[0],
            Some(loglayer_protocol::DisplayRow::FoldPlaceholder {
                run_start: 0,
                run_len: 3,
            })
        );
        // 占位行不携带文本
        let placeholder_json = serde_json::to_value(lines.rows[0].as_ref().unwrap()).unwrap();
        assert!(placeholder_json.get("content").is_none());
        assert_eq!(placeholder_json["kind"], "fold_placeholder");

        let (display_index, layout) = reveal_line_via_host(&host, 1).await.unwrap();
        assert_eq!(display_index, 1);
        assert_eq!(layout.display_len, 4);
        assert_eq!(layout.expanded_run_count, 1);
        let rows = display_rows_via_host(&host, 0, 10, None).await.unwrap();
        assert!(matches!(
            rows.rows[0].as_ref().unwrap(),
            loglayer_protocol::DisplayRow::Line {
                index: 0,
                visual_index: None,
                hidden: true,
                fold: Some(loglayer_protocol::FoldInfo { run_start: 0, run_len: 3, expanded: true }),
                ..
            }
        ));
        assert!(matches!(
            rows.rows[1].as_ref().unwrap(),
            loglayer_protocol::DisplayRow::Line { index: 1, hidden: true, fold: None, .. }
        ));

        // 全部隐藏时显示单条占位；展开后为全部真实行
        let all_hidden = temp_log("x\ny\n");
        let state2 = Arc::new(AppState::new());
        let host2 = WorkspaceHost::spawn(state2);
        open_via_host(&host2, "f", all_hidden.path().to_str().unwrap()).await;
        host2
            .execute("filter", None, view_layers(vec![layer_filter("nomatch")], None), None)
            .await
            .unwrap();
        let collapsed = display_rows_via_host(&host2, 0, 10, None).await.unwrap();
        assert_eq!(collapsed.layout.display_len, 1);
        assert_eq!(
            collapsed.rows[0],
            Some(loglayer_protocol::DisplayRow::FoldPlaceholder { run_start: 0, run_len: 2 })
        );
        let layout = set_expanded_via_host(&host2, 0, true).await.unwrap();
        assert_eq!(layout.display_len, 2);
        let rows = display_rows_via_host(&host2, 0, 10, None).await.unwrap();
        assert_eq!(rows.rows.len(), 2);
        assert!(matches!(
            rows.rows[0].as_ref().unwrap(),
            loglayer_protocol::DisplayRow::Line { index: 0, hidden: true, fold: Some(_), .. }
        ));
    }

    #[tokio::test]
    async fn folded_search_matches_follow_expansion_and_collapse_all() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let file = temp_log(
            "ERROR keep 0\nINFO hidden one\nERROR keep two\nINFO hidden two\n",
        );
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;
        let search = SearchConfigDto {
            query: "INFO".into(),
            regex: false,
            case_sensitive: false,
            whole_word: false,
            mode: SearchMode::Highlight,
            include_hidden: false,
        };
        host.execute(
            "filter-search-collapsed",
            None,
            view_layers(vec![layer_filter("ERROR")], Some(search.clone())),
            None,
        )
        .await
        .unwrap();

        // 默认关闭：折叠段中的匹配不计入计数/rank/结果
        let snapshot = host.snapshot().await.unwrap();
        let file_snap = &snapshot.open_files[0];
        assert_eq!(file_snap.visible_len, 2);
        assert_eq!(file_snap.match_count, 0);
        assert_eq!(file_snap.display_layout.search_match_count, 0);
        assert_eq!(file_snap.display_layout.hidden_run_count, 2);
        let (_, empty_page) = host
            .execute(
                "page-collapsed",
                None,
                RpcCommand::GetSearchResultsPage {
                    file_id: "f".into(),
                    start_rank: 0,
                    count: 10,
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(empty_page, RpcResult::SearchPage { rows } if rows.is_empty()));

        // 展开第一段后，该段内匹配进入有效匹配与结果列表
        let expanded = set_expanded_via_host(&host, 1, true).await.unwrap();
        assert_eq!(expanded.search_match_count, 1);
        let (_, page) = host
            .execute(
                "page-expanded",
                None,
                RpcCommand::GetSearchResultsPage {
                    file_id: "f".into(),
                    start_rank: 0,
                    count: 10,
                },
                None,
            )
            .await
            .unwrap();
        match page {
            RpcResult::SearchPage { rows } => {
                assert_eq!(rows.len(), 1);
                assert_eq!(rows[0].content, "INFO hidden one");
                assert!(rows[0].hidden);
            }
            other => panic!("unexpected result: {other:?}"),
        }
        let (_, match0) = host
            .execute(
                "match-expanded",
                None,
                RpcCommand::GetSearchMatchPhysical {
                    file_id: "f".into(),
                    rank: 0,
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(match0, RpcResult::SearchMatchPhysical { physical_index: 1 }));

        // 再展开第二段，匹配数增加到 2，按物理行序返回 rank
        let expanded_both = set_expanded_via_host(&host, 3, true).await.unwrap();
        assert_eq!(expanded_both.search_match_count, 2);
        let (_, match1) = host
            .execute(
                "match-second",
                None,
                RpcCommand::GetSearchMatchPhysical {
                    file_id: "f".into(),
                    rank: 1,
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(match1, RpcResult::SearchMatchPhysical { physical_index: 3 }));
        assert_eq!(host.snapshot().await.unwrap().open_files[0].match_count, 2);

        // 全部折叠清空展开段并同步匹配数；幂等不递增修订号
        let collapsed = collapse_all_via_host(&host).await.unwrap();
        assert_eq!(collapsed.expanded_run_count, 0);
        assert_eq!(collapsed.search_match_count, 0);
        assert!(collapsed.layout_revision > expanded_both.layout_revision);
        assert_eq!(host.snapshot().await.unwrap().open_files[0].match_count, 0);
        let again = collapse_all_via_host(&host).await.unwrap();
        assert_eq!(again.layout_revision, collapsed.layout_revision);

        // reveal 隐藏匹配会自动展开所在段并更新有效匹配数
        let (display_index, revealed) = reveal_line_via_host(&host, 3).await.unwrap();
        assert_eq!(display_index, 2);
        assert_eq!(revealed.expanded_run_count, 1);
        assert_eq!(revealed.search_match_count, 1);

        // include_hidden=true 恢复搜索全部物理行（折叠状态不影响计数）
        let mut include_hidden = search.clone();
        include_hidden.include_hidden = true;
        host.execute(
            "filter-search-include-hidden",
            None,
            view_layers(vec![layer_filter("ERROR")], Some(include_hidden)),
            None,
        )
        .await
        .unwrap();
        let raw_snapshot = host.snapshot().await.unwrap();
        assert_eq!(raw_snapshot.open_files[0].match_count, 2);
        assert_eq!(raw_snapshot.open_files[0].display_layout.expanded_run_count, 1);
        assert_eq!(
            raw_snapshot.open_files[0].display_layout.search_match_count,
            2
        );
    }

    #[tokio::test]
    async fn display_search_and_bookmark_physical_helpers() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state);
        let content = "keep alpha\nERROR hidden\nkeep beta\nERROR hidden too\nkeep gamma\n";
        let file = temp_log(content);
        open_via_host(&host, "f", file.path().to_str().unwrap()).await;
        let search = SearchConfigDto {
            query: "ERROR".into(),
            regex: false,
            case_sensitive: false,
            whole_word: false,
            mode: SearchMode::Highlight,
            include_hidden: true,
        };
        host.execute(
            "filter-search",
            None,
            view_layers(vec![layer_filter("keep")], Some(search)),
            None,
        )
        .await
        .unwrap();
        let snapshot = host.snapshot().await.unwrap();
        assert_eq!(snapshot.open_files[0].visible_len, 3);
        assert_eq!(snapshot.open_files[0].match_count, 2);

        let (_, match0) = host
            .execute(
                "match-0",
                None,
                RpcCommand::GetSearchMatchPhysical {
                    file_id: "f".into(),
                    rank: 0,
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(match0, RpcResult::SearchMatchPhysical { physical_index: 1 }));
        let (_, match1) = host
            .execute(
                "match-1",
                None,
                RpcCommand::GetSearchMatchPhysical {
                    file_id: "f".into(),
                    rank: 1,
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(match1, RpcResult::SearchMatchPhysical { physical_index: 3 }));
        let (_, match_oob) = host
            .execute(
                "match-2",
                None,
                RpcCommand::GetSearchMatchPhysical {
                    file_id: "f".into(),
                    rank: 2,
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(match_oob, RpcResult::SearchMatchPhysical { physical_index: -1 }));

        let nearest = |physical: i64, direction: loglayer_protocol::NavigationDirection| {
            let host = host.clone();
            async move {
                let (_, result) = host
                    .execute(
                        "nearest",
                        None,
                        RpcCommand::GetNearestSearchRankAtPhysical {
                            file_id: "f".into(),
                            physical_index: physical,
                            direction,
                        },
                        None,
                    )
                    .await
                    .unwrap();
                match result {
                    RpcResult::SearchRank { rank } => rank,
                    other => panic!("unexpected result: {other:?}"),
                }
            }
        };
        use loglayer_protocol::NavigationDirection::{Next, Prev};
        assert_eq!(nearest(0, Next).await, 0);
        assert_eq!(nearest(1, Next).await, 1);
        assert_eq!(nearest(3, Next).await, 0);
        assert_eq!(nearest(2, Next).await, 1);
        assert_eq!(nearest(2, Prev).await, 0);
        assert_eq!(nearest(-1, Prev).await, 1);

        // 展开隐藏搜索匹配不改变匹配计数/rank
        let (display_index, layout) = reveal_line_via_host(&host, 1).await.unwrap();
        assert_eq!(display_index, 1);
        assert_eq!(layout.expanded_run_count, 1);
        let after = host.snapshot().await.unwrap();
        assert_eq!(after.open_files[0].match_count, 2);
        assert_eq!(after.open_files[0].visible_len, 3);
        let (_, still_rank0) = host
            .execute(
                "match-0-after",
                None,
                RpcCommand::GetSearchMatchPhysical {
                    file_id: "f".into(),
                    rank: 0,
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(still_rank0, RpcResult::SearchMatchPhysical { physical_index: 1 }));

        // 搜索结果页仍标记被过滤层隐藏的匹配，展开不改变其隐藏语义
        let (_, page) = host
            .execute(
                "page",
                None,
                RpcCommand::GetSearchResultsPage {
                    file_id: "f".into(),
                    start_rank: 0,
                    count: 10,
                },
                None,
            )
            .await
            .unwrap();
        match page {
            RpcResult::SearchPage { rows } => {
                assert_eq!(rows.len(), 2);
                assert!(rows.iter().all(|row| row.hidden));
                assert_eq!(rows[0].content, "ERROR hidden");
            }
            other => panic!("unexpected result: {other:?}"),
        }

        // 书签物理行解析
        for line in [1i64, 3] {
            let (_, result) = host
                .execute(
                    "toggle-bookmark",
                    None,
                    RpcCommand::ToggleBookmark {
                        file_id: "f".into(),
                        line_index: line,
                    },
                    None,
                )
                .await
                .unwrap();
            assert!(matches!(result, RpcResult::Bookmarks { .. }));
        }
        let bookmark_nearest = |physical: i64, direction: loglayer_protocol::NavigationDirection| {
            let host = host.clone();
            async move {
                let (_, result) = host
                    .execute(
                        "bookmark-nearest",
                        None,
                        RpcCommand::GetNearestBookmarkPhysical {
                            file_id: "f".into(),
                            physical_index: physical,
                            direction,
                        },
                        None,
                    )
                    .await
                    .unwrap();
                match result {
                    RpcResult::NearestBookmarkPhysical { physical_index } => physical_index,
                    other => panic!("unexpected result: {other:?}"),
                }
            }
        };
        assert_eq!(bookmark_nearest(-1, Next).await, 1);
        assert_eq!(bookmark_nearest(1, Next).await, 3);
        assert_eq!(bookmark_nearest(3, Next).await, 1);
        assert_eq!(bookmark_nearest(3, Prev).await, 1);
        assert_eq!(bookmark_nearest(1, Prev).await, 3);
    }

    fn dto_layer(
        id: &str,
        kind: &str,
        name: &str,
        enabled: bool,
        entries: Vec<(&str, serde_json::Value)>,
    ) -> loglayer_protocol::LayerDto {
        let config = entries
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect();
        loglayer_protocol::LayerDto {
            id: id.to_string(),
            kind: kind.to_string(),
            name: name.to_string(),
            enabled,
            is_locked: None,
            is_collapsed: None,
            is_system_managed: None,
            group_id: None,
            config,
        }
    }

    fn stats_search_dto(
        query: &str,
        regex: bool,
        case_sensitive: bool,
        whole_word: bool,
        mode: SearchMode,
        include_hidden: bool,
    ) -> SearchConfigDto {
        SearchConfigDto {
            query: query.to_string(),
            regex,
            case_sensitive,
            whole_word,
            mode,
            include_hidden,
        }
    }

    async fn apply_stats_view(
        host: &WorkspaceHost,
        file_id: &str,
        layers: Vec<loglayer_protocol::LayerDto>,
        search: Option<SearchConfigDto>,
    ) {
        let (_, result) = host
            .execute(
                "stats-apply",
                None,
                RpcCommand::ApplyView {
                    file_id: file_id.to_string(),
                    layers,
                    search,
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(result, RpcResult::Ack { ok: true }), "apply_view 应返回 ack");
    }

    fn expected_stats_dto(
        state: &Arc<AppState>,
        file_id: &str,
    ) -> BTreeMap<String, LayerStatsDto> {
        let arc = state.get_session(file_id).expect("session");
        let session = arc.lock().unwrap();
        loglayer_core::stats::compute_layer_stats(
            &session.source,
            session.layers(),
            session.search_config.as_ref(),
        )
        .into_iter()
        .map(|(id, item)| {
            (
                id,
                LayerStatsDto {
                    count: item.count,
                    distribution: item.distribution,
                },
            )
        })
        .collect()
    }

    fn session_stats_cache_present(state: &Arc<AppState>, file_id: &str) -> bool {
        let arc = state.get_session(file_id).expect("session");
        let session = arc.lock().unwrap();
        session.stats_cache.is_some()
    }

    const STATS_CACHE_FIXTURE: &str =
        "ERROR Database connection\nINFO Database\nWARN Timeout\nERROR Other\nerror lower\n";

    #[tokio::test]
    async fn stats_cache_visual_only_reuses_without_compute_and_emits_once() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file_id = "stats-cache-visual";
        let file = temp_log(STATS_CACHE_FIXTURE);
        open_via_host(&host, file_id, file.path().to_str().unwrap()).await;
        let mut events = state.rpc_events.subscribe();
        stats_test_hook::reset_compute_count(file_id);

        let search = Some(stats_search_dto("Database", false, false, false, SearchMode::Highlight, false));
        let base_layers = vec![
            dto_layer("f", "FILTER", "filter", true, vec![("query", json!("ERROR"))]),
            dto_layer(
                "h",
                "HIGHLIGHT",
                "错误高亮",
                true,
                vec![
                    ("query", json!("Database")),
                    ("color", json!("#ff0000")),
                    ("opacity", json!(100)),
                ],
            ),
            dto_layer("lv", "LEVEL", "level", true, vec![("levels", json!(["ERROR", "WARN"]))]),
        ];
        apply_stats_view(&host, file_id, base_layers.clone(), search.clone()).await;
        let first = wait_stats_event(&mut events, file_id).await;
        assert_eq!(stats_test_hook::compute_count(file_id), 1);
        assert_eq!(first, expected_stats_dto(&state, file_id));
        assert!(!first.is_empty());
        assert!(first.contains_key("search"));
        assert!(drain_stats_events(&mut events, file_id).is_empty());

        // 视觉-only：颜色 / 透明度 / 名称 / 同配置重复 / SetDecorations / 搜索 mode/include_hidden。
        let mut variants: Vec<Vec<loglayer_protocol::LayerDto>> = Vec::new();
        let mut color_changed = base_layers.clone();
        color_changed[1].config.insert("color".into(), json!("#00ff00"));
        variants.push(color_changed.clone());
        let mut opacity_changed = color_changed.clone();
        opacity_changed[1].config.insert("opacity".into(), json!(50));
        variants.push(opacity_changed.clone());
        let mut renamed = opacity_changed.clone();
        renamed[1].name = "重命名高亮".into();
        variants.push(renamed.clone());
        variants.push(renamed.clone());
        for (index, layers) in variants.into_iter().enumerate() {
            apply_stats_view(&host, file_id, layers, search.clone()).await;
            let stats = wait_stats_event(&mut events, file_id).await;
            assert_eq!(
                stats_test_hook::compute_count(file_id),
                1,
                "视觉-only 变体 {index} 不得调用统计计算"
            );
            assert_eq!(stats, first, "视觉-only 变体 {index} 载荷必须逐字段一致");
            assert!(
                drain_stats_events(&mut events, file_id).is_empty(),
                "每次触发只应发布一条 StatsFinished (variant {index})"
            );
            assert!(session_stats_cache_present(&state, file_id));
        }

        let mut deco_layers = renamed.clone();
        deco_layers[1].config.insert("color".into(), json!("#0000ff"));
        let (_, deco_result) = host
            .execute(
                "stats-deco-visual",
                None,
                RpcCommand::SetDecorations {
                    file_id: file_id.into(),
                    layers: deco_layers.clone(),
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(deco_result, RpcResult::Ack { ok: true }));
        let stats = wait_stats_event(&mut events, file_id).await;
        assert_eq!(stats_test_hook::compute_count(file_id), 1);
        assert_eq!(stats, first);
        assert!(drain_stats_events(&mut events, file_id).is_empty());

        let search_mode_changed = Some(stats_search_dto(
            "Database",
            false,
            false,
            false,
            SearchMode::Filter,
            true,
        ));
        apply_stats_view(&host, file_id, deco_layers, search_mode_changed).await;
        let stats = wait_stats_event(&mut events, file_id).await;
        assert_eq!(
            stats_test_hook::compute_count(file_id),
            1,
            "搜索 mode/includeHidden 变化不得触发统计重算"
        );
        assert_eq!(stats, first);
        assert!(drain_stats_events(&mut events, file_id).is_empty());
    }

    #[tokio::test]
    async fn stats_cache_empty_stats_reuses_visual_only_without_scan() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file_id = "stats-cache-empty";
        let file = temp_log(STATS_CACHE_FIXTURE);
        open_via_host(&host, file_id, file.path().to_str().unwrap()).await;
        let mut events = state.rpc_events.subscribe();
        stats_test_hook::reset_compute_count(file_id);

        let layers = vec![dto_layer(
            "off",
            "HIGHLIGHT",
            "off",
            false,
            vec![("query", json!("ERROR")), ("color", json!("#ff0000"))],
        )];
        apply_stats_view(&host, file_id, layers.clone(), None).await;
        let first = wait_stats_event(&mut events, file_id).await;
        assert!(first.is_empty());
        assert_eq!(stats_test_hook::compute_count(file_id), 1);

        let mut recolored = layers;
        recolored[0].config.insert("color".into(), json!("#00ff00"));
        apply_stats_view(&host, file_id, recolored, None).await;
        let stats = wait_stats_event(&mut events, file_id).await;
        assert!(stats.is_empty());
        assert_eq!(
            stats_test_hook::compute_count(file_id),
            1,
            "空统计缓存命中不应再调用统计计算"
        );
        assert!(drain_stats_events(&mut events, file_id).is_empty());
    }

    #[tokio::test]
    async fn stats_cache_recomputes_for_layer_dependencies() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file_id = "stats-cache-layer-deps";
        let file = temp_log(STATS_CACHE_FIXTURE);
        open_via_host(&host, file_id, file.path().to_str().unwrap()).await;
        let mut events = state.rpc_events.subscribe();
        stats_test_hook::reset_compute_count(file_id);

        let mut expected_calls = 0u64;
        macro_rules! run_view {
            ($layers:expr) => {{
                apply_stats_view(&host, file_id, $layers, None).await;
                let stats = wait_stats_event(&mut events, file_id).await;
                expected_calls += 1;
                assert_eq!(stats_test_hook::compute_count(file_id), expected_calls);
                assert_eq!(stats, expected_stats_dto(&state, file_id));
                assert!(drain_stats_events(&mut events, file_id).is_empty());
                stats
            }};
        }

        let f = dto_layer("f", "FILTER", "filter", true, vec![("query", json!("ERROR"))]);
        let h = dto_layer(
            "h",
            "HIGHLIGHT",
            "h",
            true,
            vec![
                ("query", json!("Database")),
                ("regex", json!(false)),
                ("caseSensitive", json!(false)),
                ("wholeWord", json!(false)),
                ("color", json!("#ff0000")),
            ],
        );
        let first = run_view!(vec![f.clone(), h.clone()]);

        let mut changed = h.clone();
        changed.config.insert("query".into(), json!("Timeout"));
        let second = run_view!(vec![f.clone(), changed]);
        assert_ne!(second, first);

        let mut changed = h.clone();
        changed.config.insert("regex".into(), json!(true));
        changed.config.insert("query".into(), json!("Database|Timeout"));
        let _ = run_view!(vec![f.clone(), changed]);

        let mut changed = h.clone();
        changed.config.insert("caseSensitive".into(), json!(true));
        changed.config.insert("query".into(), json!("database"));
        let _ = run_view!(vec![f.clone(), changed]);

        let mut changed = h.clone();
        changed.config.insert("wholeWord".into(), json!(true));
        let _ = run_view!(vec![f.clone(), changed]);

        let mut disabled = h.clone();
        disabled.enabled = false;
        let disabled_stats = run_view!(vec![f.clone(), disabled]);
        assert!(!disabled_stats.contains_key("h"));
        let enabled_stats = run_view!(vec![f.clone(), h.clone()]);
        assert!(enabled_stats.contains_key("h"));

        let mut renamed = h.clone();
        renamed.id = "h2".into();
        let renamed_stats = run_view!(vec![f.clone(), renamed.clone()]);
        assert!(!renamed_stats.contains_key("h") && renamed_stats.contains_key("h2"));

        let mut kind_changed = renamed.clone();
        kind_changed.kind = "ROWTINT".into();
        let _ = run_view!(vec![f.clone(), kind_changed]);

        // 顺序变化：HIGHLIGHT 放到 FILTER 之前，失去父过滤约束，键与结果都应变化。
        let reordered = run_view!(vec![h.clone(), f.clone()]);
        assert_ne!(reordered, first);

        // 回退到先前配置：单条缓存未命中必须重算并返回正确结果，不得返回过期条目。
        let back = run_view!(vec![f, h]);
        assert_eq!(back, first);
    }

    #[tokio::test]
    async fn stats_cache_recomputes_for_parse_layers_effective_enabled_folding() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file_id = "stats-cache-group-folding";
        let file = temp_log(STATS_CACHE_FIXTURE);
        open_via_host(&host, file_id, file.path().to_str().unwrap()).await;
        let mut events = state.rpc_events.subscribe();
        stats_test_hook::reset_compute_count(file_id);

        let folder = dto_layer("p", "FOLDER", "folder", false, vec![]);
        let mut child = dto_layer("h", "HIGHLIGHT", "h", true, vec![("query", json!("ERROR"))]);
        child.group_id = Some("p".into());

        apply_stats_view(&host, file_id, vec![folder.clone(), child.clone()], None).await;
        let disabled_stats = wait_stats_event(&mut events, file_id).await;
        assert_eq!(stats_test_hook::compute_count(file_id), 1);
        assert!(disabled_stats.is_empty(), "祖先文件夹禁用时子层有效 enabled=false 不参与统计");
        assert_eq!(disabled_stats, expected_stats_dto(&state, file_id));

        child.group_id = None;
        apply_stats_view(&host, file_id, vec![folder.clone(), child.clone()], None).await;
        let enabled_stats = wait_stats_event(&mut events, file_id).await;
        assert_eq!(stats_test_hook::compute_count(file_id), 2);
        assert!(enabled_stats.contains_key("h"));
        assert_eq!(enabled_stats, expected_stats_dto(&state, file_id));

        child.is_system_managed = Some(true);
        apply_stats_view(&host, file_id, vec![folder.clone(), child.clone()], None).await;
        let system_stats = wait_stats_event(&mut events, file_id).await;
        assert_eq!(stats_test_hook::compute_count(file_id), 3);
        assert!(system_stats.is_empty());
        assert_eq!(system_stats, expected_stats_dto(&state, file_id));

        child.is_system_managed = Some(false);
        apply_stats_view(&host, file_id, vec![folder.clone(), child.clone()], None).await;
        let _ = wait_stats_event(&mut events, file_id).await;
        assert_eq!(stats_test_hook::compute_count(file_id), 4);

        // isSystemManaged=false 下视觉-only 变化应命中缓存。
        child.config.insert("color".into(), json!("#00ff00"));
        apply_stats_view(&host, file_id, vec![folder, child], None).await;
        let reused = wait_stats_event(&mut events, file_id).await;
        assert_eq!(
            stats_test_hook::compute_count(file_id),
            4,
            "不改变有效 enabled 的视觉变化不得重算"
        );
        assert!(reused.contains_key("h"));
        assert!(drain_stats_events(&mut events, file_id).is_empty());
    }

    #[tokio::test]
    async fn stats_cache_recomputes_for_search_and_level_dependencies() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file_id = "stats-cache-search-level";
        let file = temp_log(STATS_CACHE_FIXTURE);
        open_via_host(&host, file_id, file.path().to_str().unwrap()).await;
        let mut events = state.rpc_events.subscribe();
        stats_test_hook::reset_compute_count(file_id);

        let highlight = dto_layer(
            "h",
            "HIGHLIGHT",
            "h",
            true,
            vec![("query", json!("Database")), ("color", json!("#ff0000"))],
        );
        let level = dto_layer(
            "lv",
            "LEVEL",
            "lv",
            true,
            vec![("levels", json!(["ERROR", "WARN"]))],
        );
        let mut expected_calls = 0u64;
        macro_rules! run_view {
            ($layers:expr, $search:expr) => {{
                apply_stats_view(&host, file_id, $layers, $search).await;
                let stats = wait_stats_event(&mut events, file_id).await;
                expected_calls += 1;
                assert_eq!(stats_test_hook::compute_count(file_id), expected_calls);
                assert_eq!(stats, expected_stats_dto(&state, file_id));
                assert!(drain_stats_events(&mut events, file_id).is_empty());
                stats
            }};
        }

        let search = Some(stats_search_dto("Database", false, false, false, SearchMode::Highlight, false));
        let first = run_view!(vec![highlight.clone(), level.clone()], search.clone());
        assert!(first.contains_key("search"));

        let search_word = Some(stats_search_dto("Database", false, false, true, SearchMode::Highlight, false));
        let _ = run_view!(vec![highlight.clone(), level.clone()], search_word.clone());

        // mode/includeHidden 变化不重算，直接命中既有缓存。
        let search_flag_only = Some(stats_search_dto("Database", false, false, true, SearchMode::Filter, true));
        apply_stats_view(&host, file_id, vec![highlight.clone(), level.clone()], search_flag_only).await;
        let reused = wait_stats_event(&mut events, file_id).await;
        assert_eq!(
            stats_test_hook::compute_count(file_id),
            expected_calls,
            "仅 mode/includeHidden 变化应命中缓存"
        );
        assert_eq!(reused, expected_stats_dto(&state, file_id));
        assert!(drain_stats_events(&mut events, file_id).is_empty());

        let _ = run_view!(
            vec![highlight.clone(), level.clone()],
            Some(stats_search_dto("Timeout", false, false, true, SearchMode::Highlight, false))
        );
        let _ = run_view!(
            vec![highlight.clone(), level.clone()],
            Some(stats_search_dto("Database", true, false, false, SearchMode::Highlight, false))
        );
        let _ = run_view!(
            vec![highlight.clone(), level.clone()],
            Some(stats_search_dto("Database", false, true, false, SearchMode::Highlight, false))
        );
        let no_search = run_view!(vec![highlight.clone(), level.clone()], None);
        assert!(!no_search.contains_key("search"));

        let level_two = dto_layer("lv", "LEVEL", "lv", true, vec![("levels", json!(["ERROR", "INFO"]))]);
        let two_stats = run_view!(vec![highlight.clone(), level_two], None);
        assert!(two_stats.contains_key("lv"));

        let level_empty = dto_layer("lv", "LEVEL", "lv", true, vec![("levels", json!([]))]);
        let empty_stats = run_view!(vec![highlight.clone(), level_empty], None);
        assert!(!empty_stats.contains_key("lv"));

        let level_mixed = dto_layer(
            "lv",
            "LEVEL",
            "lv",
            true,
            vec![("levels", json!(["ERROR", 3, "", null, "WARN"]))],
        );
        let mixed_stats = run_view!(vec![highlight.clone(), level_mixed], None);
        assert!(mixed_stats.contains_key("lv"));

        let level_non_array = dto_layer("lv", "LEVEL", "lv", true, vec![("levels", json!("ERROR"))]);
        let non_array_stats = run_view!(vec![highlight.clone(), level_non_array], None);
        assert!(!non_array_stats.contains_key("lv"));

        let level_null = dto_layer("lv", "LEVEL", "lv", true, vec![("levels", serde_json::Value::Null)]);
        let null_stats = run_view!(vec![highlight.clone(), level_null], None);
        assert!(null_stats.contains_key("lv"));

        // 缺失 levels 与 null 归一化默认列表，键相同 -> 命中，不重算。
        let level_missing = dto_layer("lv", "LEVEL", "lv", true, vec![]);
        apply_stats_view(&host, file_id, vec![highlight.clone(), level_missing], None).await;
        let default_reused = wait_stats_event(&mut events, file_id).await;
        assert_eq!(
            stats_test_hook::compute_count(file_id),
            expected_calls,
            "缺失 levels 与 null 默认列表键相同应复用"
        );
        assert_eq!(default_reused, null_stats);
        assert_eq!(default_reused, expected_stats_dto(&state, file_id));
        assert!(drain_stats_events(&mut events, file_id).is_empty());
    }

    #[tokio::test]
    async fn stats_cache_inflight_visual_change_cancels_and_rescans_without_stale_event() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file_id = "stats-cache-inflight";
        let file = temp_log(STATS_CACHE_FIXTURE);
        open_via_host(&host, file_id, file.path().to_str().unwrap()).await;
        let mut events = state.rpc_events.subscribe();
        stats_test_hook::reset_compute_count(file_id);

        let first_layers = || {
            vec![dto_layer(
                "h",
                "HIGHLIGHT",
                "h",
                true,
                vec![
                    ("query", json!("ERROR")),
                    ("color", json!("#ff0000")),
                    ("opacity", json!(100)),
                ],
            )]
        };
        let (entered_rx, release_tx) = stats_test_hook::arm_publish_gate(file_id);
        apply_stats_view(&host, file_id, first_layers(), None).await;
        wait_test_signal(entered_rx).await;
        // 首次结果尚未发布，缓存为空；此刻视觉-only 变化按未命中取消旧任务并重扫。
        let (old_seq, cache_is_none) = {
            let arc = state.get_session(file_id).unwrap();
            let session = arc.lock().unwrap();
            (session.stats_seq, session.stats_cache.is_none())
        };
        assert_eq!(old_seq, 1);
        assert!(cache_is_none, "首次统计未发布前缓存必须为空");
        let old_done_rx = stats_test_hook::arm_done(file_id, old_seq);

        let mut recolored = first_layers();
        recolored[0].config.insert("color".into(), json!("#00ff00"));
        apply_stats_view(&host, file_id, recolored.clone(), None).await;
        let stats = wait_stats_event(&mut events, file_id).await;
        assert_eq!(stats, expected_stats_dto(&state, file_id));
        assert_eq!(
            stats_test_hook::compute_count(file_id),
            2,
            "在途视觉-only 变化允许取消旧扫描并重扫"
        );
        release_tx.send(()).unwrap();
        wait_test_signal(old_done_rx).await;
        assert!(drain_stats_events(&mut events, file_id).is_empty());
        {
            let arc = state.get_session(file_id).unwrap();
            let session = arc.lock().unwrap();
            assert_eq!(session.stats_seq, 2, "后续视觉-only 提交必须递增 stats_seq");
            assert!(session.stats_cache.is_some(), "最新结果应写入缓存");
        }
        // 完成后再视觉-only 提交应命中缓存，不增加计算次数。
        apply_stats_view(&host, file_id, recolored, None).await;
        let final_stats = wait_stats_event(&mut events, file_id).await;
        assert_eq!(stats_test_hook::compute_count(file_id), 2);
        assert_eq!(final_stats, stats);
        assert!(drain_stats_events(&mut events, file_id).is_empty());
    }

    #[tokio::test]
    async fn stats_cache_hit_publish_race_preempted_by_new_commit_and_rapid_hits() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file_id = "stats-cache-hit-race";
        let file = temp_log(STATS_CACHE_FIXTURE);
        open_via_host(&host, file_id, file.path().to_str().unwrap()).await;
        let mut events = state.rpc_events.subscribe();
        stats_test_hook::reset_compute_count(file_id);

        let base = vec![dto_layer(
            "h",
            "HIGHLIGHT",
            "h",
            true,
            vec![("query", json!("Database")), ("color", json!("#ff0000"))],
        )];
        apply_stats_view(&host, file_id, base.clone(), None).await;
        let first = wait_stats_event(&mut events, file_id).await;
        assert_eq!(stats_test_hook::compute_count(file_id), 1);

        // 命中任务发布前被新的依赖变化提交取代：旧命中不得发布，仅新结果发布。
        let (entered_rx, release_tx) = stats_test_hook::arm_publish_gate(file_id);
        let mut recolored = base.clone();
        recolored[0].config.insert("color".into(), json!("#00ff00"));
        apply_stats_view(&host, file_id, recolored.clone(), None).await;
        wait_test_signal(entered_rx).await;
        let (old_seq, old_token) = {
            let arc = state.get_session(file_id).unwrap();
            let session = arc.lock().unwrap();
            (
                session.stats_seq,
                session.stats_cancel.clone().expect("hit token"),
            )
        };
        assert_eq!(old_seq, 2);
        let old_done_rx = stats_test_hook::arm_done(file_id, old_seq);

        let mut dependency = base.clone();
        dependency[0].config.insert("query".into(), json!("Timeout"));
        apply_stats_view(&host, file_id, dependency.clone(), None).await;
        let new_stats = wait_stats_event(&mut events, file_id).await;
        assert_eq!(stats_test_hook::compute_count(file_id), 2);
        assert_eq!(new_stats, expected_stats_dto(&state, file_id));
        assert_ne!(new_stats, first);
        assert!(old_token.is_cancelled(), "新提交必须取消旧命中令牌");
        release_tx.send(()).unwrap();
        wait_test_signal(old_done_rx).await;
        assert!(drain_stats_events(&mut events, file_id).is_empty());

        // 快速连续两次视觉-only 命中：仅最后一次事件可见，不重算。
        let (entered_rx, release_tx) = stats_test_hook::arm_publish_gate(file_id);
        let mut hit_one = dependency.clone();
        hit_one[0].config.insert("color".into(), json!("#0000ff"));
        apply_stats_view(&host, file_id, hit_one, None).await;
        wait_test_signal(entered_rx).await;
        let (hit_seq, hit_token) = {
            let arc = state.get_session(file_id).unwrap();
            let session = arc.lock().unwrap();
            (
                session.stats_seq,
                session.stats_cancel.clone().expect("hit token"),
            )
        };
        let hit_done_rx = stats_test_hook::arm_done(file_id, hit_seq);
        let mut hit_two = dependency;
        hit_two[0].config.insert("color".into(), json!("#000000"));
        apply_stats_view(&host, file_id, hit_two, None).await;
        let latest = wait_stats_event(&mut events, file_id).await;
        assert_eq!(stats_test_hook::compute_count(file_id), 2);
        assert_eq!(latest, new_stats);
        assert!(hit_token.is_cancelled(), "后续视觉-only 命中必须取消前一个命中任务");
        release_tx.send(()).unwrap();
        wait_test_signal(hit_done_rx).await;
        assert!(drain_stats_events(&mut events, file_id).is_empty());
    }

    #[tokio::test]
    async fn stats_cache_hit_cancels_inflight_different_key_scan() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file_id = "stats-cache-hit-cancels-scan";
        let file = temp_log(STATS_CACHE_FIXTURE);
        open_via_host(&host, file_id, file.path().to_str().unwrap()).await;
        let mut events = state.rpc_events.subscribe();
        stats_test_hook::reset_compute_count(file_id);

        let base = vec![dto_layer(
            "h",
            "HIGHLIGHT",
            "h",
            true,
            vec![("query", json!("Database"))],
        )];
        apply_stats_view(&host, file_id, base.clone(), None).await;
        let first = wait_stats_event(&mut events, file_id).await;
        assert_eq!(stats_test_hook::compute_count(file_id), 1);

        let (entered_rx, release_tx) = stats_test_hook::arm_publish_gate(file_id);
        let mut dependency = base.clone();
        dependency[0].config.insert("query".into(), json!("Timeout"));
        apply_stats_view(&host, file_id, dependency.clone(), None).await;
        wait_test_signal(entered_rx).await;
        let (scan_seq, scan_token) = {
            let arc = state.get_session(file_id).unwrap();
            let session = arc.lock().unwrap();
            (
                session.stats_seq,
                session.stats_cancel.clone().expect("scan token"),
            )
        };
        let scan_done_rx = stats_test_hook::arm_done(file_id, scan_seq);

        // 命中缓存 A 的触发取代正在扫描的 B；B 不得发布，A 的缓存结果发布。
        let mut hit = base;
        hit[0].config.insert("color".into(), json!("#00ff00"));
        apply_stats_view(&host, file_id, hit, None).await;
        let hit_stats = wait_stats_event(&mut events, file_id).await;
        assert_eq!(hit_stats, first);
        assert_eq!(stats_test_hook::compute_count(file_id), 2);
        assert!(scan_token.is_cancelled(), "命中触发必须取消在途不同键扫描");
        release_tx.send(()).unwrap();
        wait_test_signal(scan_done_rx).await;
        assert!(drain_stats_events(&mut events, file_id).is_empty());
    }

    #[tokio::test]
    async fn stats_cache_cleared_on_close_reopen_and_session_replacement() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file_id = "stats-cache-lifecycle";
        let file = temp_log(STATS_CACHE_FIXTURE);
        let path = file.path().to_string_lossy().to_string();
        open_via_host(&host, file_id, &path).await;
        let mut events = state.rpc_events.subscribe();
        stats_test_hook::reset_compute_count(file_id);

        let layers = vec![dto_layer(
            "h",
            "HIGHLIGHT",
            "h",
            true,
            vec![("query", json!("ERROR"))],
        )];
        apply_stats_view(&host, file_id, layers.clone(), None).await;
        let first = wait_stats_event(&mut events, file_id).await;
        assert_eq!(stats_test_hook::compute_count(file_id), 1);
        assert!(session_stats_cache_present(&state, file_id));

        let old_session = state.get_session(file_id).unwrap();
        let (_, closed) = host
            .execute(
                "stats-close",
                None,
                RpcCommand::CloseFile {
                    file_id: file_id.into(),
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(closed, RpcResult::Ack { ok: true }));
        {
            let guard = old_session.lock().unwrap();
            assert!(guard.stats_cache.is_none(), "关闭文件必须清空统计缓存");
            assert!(guard.stats_cancel.is_none(), "关闭文件必须取走统计令牌");
        }

        open_via_host(&host, file_id, &path).await;
        apply_stats_view(&host, file_id, layers.clone(), None).await;
        let reopened = wait_stats_event(&mut events, file_id).await;
        assert_eq!(reopened, first);
        assert_eq!(
            stats_test_hook::compute_count(file_id),
            2,
            "重开新会话必须重新计算，不得复用旧会话缓存"
        );
        apply_stats_view(&host, file_id, layers.clone(), None).await;
        let hit = wait_stats_event(&mut events, file_id).await;
        assert_eq!(hit, first);
        assert_eq!(stats_test_hook::compute_count(file_id), 2);

        // 替换同一 file_id 的旧会话（CommitOpen）必须清旧缓存并取消旧令牌。
        let old_session = state.get_session(file_id).unwrap();
        open_via_host(&host, file_id, &path).await;
        {
            let guard = old_session.lock().unwrap();
            assert!(guard.stats_cache.is_none(), "会话替换必须清空旧缓存");
            assert!(guard.stats_cancel.is_none(), "会话替换必须取走旧令牌");
        }
        apply_stats_view(&host, file_id, layers, None).await;
        let replaced = wait_stats_event(&mut events, file_id).await;
        assert_eq!(replaced, first);
        assert_eq!(stats_test_hook::compute_count(file_id), 3);
    }

    #[tokio::test]
    async fn stats_cache_hit_publish_cancelled_on_close_replace_and_stale() {
        // close
        {
            let state = Arc::new(AppState::new());
            let host = WorkspaceHost::spawn(state.clone());
            let file_id = "stats-hit-close";
            let file = temp_log(STATS_CACHE_FIXTURE);
            open_via_host(&host, file_id, file.path().to_str().unwrap()).await;
            let mut events = state.rpc_events.subscribe();
            stats_test_hook::reset_compute_count(file_id);
            let base = vec![dto_layer(
                "h",
                "HIGHLIGHT",
                "h",
                true,
                vec![("query", json!("ERROR")), ("color", json!("#ff0000"))],
            )];
            apply_stats_view(&host, file_id, base.clone(), None).await;
            let _ = wait_stats_event(&mut events, file_id).await;
            let (entered_rx, release_tx) = stats_test_hook::arm_publish_gate(file_id);
            let mut visual = base;
            visual[0].config.insert("color".into(), json!("#00ff00"));
            apply_stats_view(&host, file_id, visual, None).await;
            wait_test_signal(entered_rx).await;
            let (seq, token) = {
                let arc = state.get_session(file_id).unwrap();
                let session = arc.lock().unwrap();
                (session.stats_seq, session.stats_cancel.clone().expect("hit token"))
            };
            let done_rx = stats_test_hook::arm_done(file_id, seq);
            let (_, closed) = host
                .execute("close-hit", None, RpcCommand::CloseFile { file_id: file_id.into() }, None)
                .await
                .unwrap();
            assert!(matches!(closed, RpcResult::Ack { ok: true }));
            assert!(token.is_cancelled());
            assert!(state.get_session(file_id).is_none());
            release_tx.send(()).unwrap();
            wait_test_signal(done_rx).await;
            assert!(drain_stats_events(&mut events, file_id).is_empty());
        }
        // session replacement
        {
            let state = Arc::new(AppState::new());
            let host = WorkspaceHost::spawn(state.clone());
            let file_id = "stats-hit-replace";
            let file = temp_log(STATS_CACHE_FIXTURE);
            let path = file.path().to_string_lossy().to_string();
            open_via_host(&host, file_id, &path).await;
            let mut events = state.rpc_events.subscribe();
            stats_test_hook::reset_compute_count(file_id);
            let base = vec![dto_layer(
                "h",
                "HIGHLIGHT",
                "h",
                true,
                vec![("query", json!("ERROR"))],
            )];
            apply_stats_view(&host, file_id, base.clone(), None).await;
            let _ = wait_stats_event(&mut events, file_id).await;
            let (entered_rx, release_tx) = stats_test_hook::arm_publish_gate(file_id);
            apply_stats_view(&host, file_id, base, None).await;
            wait_test_signal(entered_rx).await;
            let (seq, token) = {
                let arc = state.get_session(file_id).unwrap();
                let session = arc.lock().unwrap();
                (session.stats_seq, session.stats_cancel.clone().expect("hit token"))
            };
            let done_rx = stats_test_hook::arm_done(file_id, seq);
            open_via_host(&host, file_id, &path).await;
            assert!(token.is_cancelled());
            release_tx.send(()).unwrap();
            wait_test_signal(done_rx).await;
            assert!(drain_stats_events(&mut events, file_id).is_empty());
        }
        // stale
        {
            let state = Arc::new(AppState::new());
            let host = WorkspaceHost::spawn(state.clone());
            let file_id = "stats-hit-stale";
            let file = temp_log(STATS_CACHE_FIXTURE);
            open_via_host(&host, file_id, file.path().to_str().unwrap()).await;
            let mut events = state.rpc_events.subscribe();
            stats_test_hook::reset_compute_count(file_id);
            let base = vec![dto_layer(
                "h",
                "HIGHLIGHT",
                "h",
                true,
                vec![("query", json!("ERROR"))],
            )];
            apply_stats_view(&host, file_id, base.clone(), None).await;
            let _ = wait_stats_event(&mut events, file_id).await;
            let (entered_rx, release_tx) = stats_test_hook::arm_publish_gate(file_id);
            apply_stats_view(&host, file_id, base, None).await;
            wait_test_signal(entered_rx).await;
            let (seq, token) = {
                let arc = state.get_session(file_id).unwrap();
                let session = arc.lock().unwrap();
                (session.stats_seq, session.stats_cancel.clone().expect("hit token"))
            };
            let done_rx = stats_test_hook::arm_done(file_id, seq);
            std::fs::write(file.path(), b"INFO replaced line\n").unwrap();
            let err = host
                .execute(
                    "stale-hit",
                    None,
                    RpcCommand::GetFileInfo { file_id: file_id.into() },
                    None,
                )
                .await
                .expect_err("源改写后必须返回 Stale");
            assert_eq!(err.code, RpcErrorCode::Stale);
            assert!(token.is_cancelled());
            {
                let arc = state.get_session(file_id).unwrap();
                let session = arc.lock().unwrap();
                assert!(session.stats_cache.is_none(), "Stale 检测必须清空统计缓存");
                assert!(session.stats_cancel.is_none(), "Stale 检测必须取走统计令牌");
            }
            release_tx.send(()).unwrap();
            wait_test_signal(done_rx).await;
            assert!(drain_stats_events(&mut events, file_id).is_empty());
        }
    }

    #[tokio::test]
    async fn stats_cache_recomputes_after_watch_append_rewrite_and_encoding_switch() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file_id = "stats-cache-source-version";
        let file = temp_log("ERROR old\nINFO line\n");
        open_via_host(&host, file_id, file.path().to_str().unwrap()).await;
        let mut events = state.rpc_events.subscribe();
        stats_test_hook::reset_compute_count(file_id);
        let layers = vec![dto_layer(
            "h",
            "HIGHLIGHT",
            "h",
            true,
            vec![("query", json!("ERROR")), ("color", json!("#ff0000"))],
        )];
        apply_stats_view(&host, file_id, layers.clone(), None).await;
        let first = wait_stats_event(&mut events, file_id).await;
        assert_eq!(stats_test_hook::compute_count(file_id), 1);
        assert_eq!(first["h"].count, 1);

        // watch append -> 新 generation/size/line_count/fingerprint；重算并得到新计数。
        std::fs::OpenOptions::new()
            .append(true)
            .open(file.path())
            .unwrap()
            .write_all(b"ERROR added\n")
            .unwrap();
        let (_, watch_result) = host
            .execute(
                "watch-append",
                None,
                RpcCommand::CheckFileWatch { file_id: file_id.into() },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(watch_result, RpcResult::FileWatch { .. }));
        let appended = wait_stats_event(&mut events, file_id).await;
        assert_eq!(stats_test_hook::compute_count(file_id), 2);
        assert_eq!(appended["h"].count, 2);
        assert_eq!(appended, expected_stats_dto(&state, file_id));

        let mut recolored = layers.clone();
        recolored[0].config.insert("color".into(), json!("#00ff00"));
        apply_stats_view(&host, file_id, recolored.clone(), None).await;
        let hit = wait_stats_event(&mut events, file_id).await;
        assert_eq!(stats_test_hook::compute_count(file_id), 2, "新源版本上的视觉-only 应命中缓存");
        assert_eq!(hit, appended);

        // watch rewrite/truncate -> 新 generation；重算并得到新计数。
        std::fs::write(file.path(), b"ERROR fresh\n").unwrap();
        let (_, rewrite_result) = host
            .execute(
                "watch-rewrite",
                None,
                RpcCommand::CheckFileWatch { file_id: file_id.into() },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(rewrite_result, RpcResult::FileWatch { .. }));
        let rewritten = wait_stats_event(&mut events, file_id).await;
        assert_eq!(stats_test_hook::compute_count(file_id), 3);
        assert_eq!(rewritten["h"].count, 1);
        assert_eq!(rewritten, expected_stats_dto(&state, file_id));

        // 编码切换（显式 utf-8）-> 新 generation/source；重算。
        let (_, encoding_result) = host
            .execute(
                "encoding-switch",
                None,
                RpcCommand::SetFileEncoding {
                    file_id: file_id.into(),
                    encoding: "utf-8".into(),
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(encoding_result, RpcResult::Ack { ok: true }));
        let switched = wait_stats_event(&mut events, file_id).await;
        assert_eq!(stats_test_hook::compute_count(file_id), 4);
        assert_eq!(switched, expected_stats_dto(&state, file_id));

        apply_stats_view(&host, file_id, recolored, None).await;
        let post_encoding_hit = wait_stats_event(&mut events, file_id).await;
        assert_eq!(stats_test_hook::compute_count(file_id), 4);
        assert_eq!(post_encoding_hit, switched);
    }

    #[tokio::test]
    async fn stats_cache_isolated_between_files_and_readonly_paths_unchanged() {
        let state = Arc::new(AppState::new());
        let host = WorkspaceHost::spawn(state.clone());
        let file_a = temp_log(STATS_CACHE_FIXTURE);
        let file_b = temp_log("ERROR only one line\n");
        let (id_a, id_b) = ("stats-cache-file-a", "stats-cache-file-b");
        open_via_host(&host, id_a, file_a.path().to_str().unwrap()).await;
        open_via_host(&host, id_b, file_b.path().to_str().unwrap()).await;
        let mut events = state.rpc_events.subscribe();
        stats_test_hook::reset_compute_count(id_a);
        stats_test_hook::reset_compute_count(id_b);

        let layers_a = vec![dto_layer(
            "h",
            "HIGHLIGHT",
            "h",
            true,
            vec![("query", json!("ERROR")), ("color", json!("#ff0000"))],
        )];
        let layers_b = vec![dto_layer(
            "h",
            "HIGHLIGHT",
            "h",
            true,
            vec![("query", json!("ERROR")), ("color", json!("#00ff00"))],
        )];
        apply_stats_view(&host, id_a, layers_a.clone(), None).await;
        apply_stats_view(&host, id_b, layers_b.clone(), None).await;
        let mut stats_a: Option<BTreeMap<String, LayerStatsDto>> = None;
        let mut stats_b: Option<BTreeMap<String, LayerStatsDto>> = None;
        while stats_a.is_none() || stats_b.is_none() {
            let event = tokio::time::timeout(
                std::time::Duration::from_secs(5),
                events.recv(),
            )
            .await
            .expect("等待多文件 statsFinished 超时")
            .expect("事件通道关闭");
            if let loglayer_protocol::RpcEventKind::StatsFinished {
                file_id: event_file,
                stats,
            } = event.event
            {
                if event_file == id_a {
                    stats_a = Some(stats);
                } else if event_file == id_b {
                    stats_b = Some(stats);
                }
            }
        }
        let stats_a = stats_a.unwrap();
        let stats_b = stats_b.unwrap();
        assert_eq!(stats_test_hook::compute_count(id_a), 1);
        assert_eq!(stats_test_hook::compute_count(id_b), 1);
        assert_ne!(stats_a["h"].count, stats_b["h"].count);

        let snapshot_before = host.snapshot().await.unwrap();
        let mut visual_a = layers_a.clone();
        visual_a[0].config.insert("color".into(), json!("#0000ff"));
        apply_stats_view(&host, id_a, visual_a, None).await;
        let hit_a = wait_stats_event(&mut events, id_a).await;
        assert_eq!(stats_test_hook::compute_count(id_a), 1);
        assert_eq!(stats_test_hook::compute_count(id_b), 1);
        assert_eq!(hit_a, stats_a);

        let snapshot_after = host.snapshot().await.unwrap();
        assert_eq!(snapshot_before.open_files.len(), snapshot_after.open_files.len());
        for (before, after) in snapshot_before
            .open_files
            .iter()
            .zip(snapshot_after.open_files.iter())
        {
            assert_eq!(before.file_id, after.file_id);
            assert_eq!(before.visible_len, after.visible_len);
            assert_eq!(before.match_count, after.match_count);
            assert_eq!(before.revision, after.revision);
        }
        let (_, exported) = host
            .execute(
                "export-cache",
                None,
                RpcCommand::ExportVisibleContent {
                    file_id: id_a.into(),
                    format: ProtoExportFormat::Txt,
                    include_line_numbers: false,
                },
                None,
            )
            .await
            .unwrap();
        match exported {
            RpcResult::ExportContent { export } => {
                assert!(export.content.contains("ERROR Database connection"));
            }
            other => panic!("unexpected export result: {other:?}"),
        }
        assert!(drain_stats_events(&mut events, id_a).is_empty());
        assert!(drain_stats_events(&mut events, id_b).is_empty());
    }

}
