//! 单一类型化 RPC 信封：命令、响应、事件、取消、订阅与快照。
//!
//! 所有业务载荷以结构化字段一次序列化传输，不使用二次编码的 JSON 字符串。

use crate::domain::{ContentAnchor, Principal, SourceId, SourceVersion};
use crate::error::{RpcError, RpcErrorCode};
use crate::RPC_PROTOCOL_VERSION;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use ts_rs::TS;

// ---------------------------------------------------------------------------
// 配置与领域 DTO
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct LayerDto {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_locked: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_collapsed: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_system_managed: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
    #[serde(default)]
    pub config: BTreeMap<String, Value>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Default, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "snake_case")]
pub enum SearchMode {
    #[default]
    Highlight,
    Filter,
}

impl SearchMode {
    pub fn as_str(self) -> &'static str {
        match self {
            SearchMode::Highlight => "highlight",
            SearchMode::Filter => "filter",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "highlight" => Some(SearchMode::Highlight),
            "filter" => Some(SearchMode::Filter),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct SearchConfigDto {
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub regex: bool,
    #[serde(default)]
    pub case_sensitive: bool,
    #[serde(default)]
    pub whole_word: bool,
    #[serde(default)]
    pub mode: SearchMode,
    /// 是否搜索当前处于折叠状态的隐藏段（默认关闭）。
    #[serde(default)]
    pub include_hidden: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct LayerStatsDto {
    pub count: u64,
    pub distribution: Vec<f64>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "snake_case")]
pub enum NavigationDirection {
    Next,
    Prev,
}

impl NavigationDirection {
    pub fn as_str(self) -> &'static str {
        match self {
            NavigationDirection::Next => "next",
            NavigationDirection::Prev => "prev",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    Txt,
    Json,
    Csv,
}

impl ExportFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            ExportFormat::Txt => "txt",
            ExportFormat::Json => "json",
            ExportFormat::Csv => "csv",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.to_lowercase().as_str() {
            "txt" => Some(ExportFormat::Txt),
            "json" => Some(ExportFormat::Json),
            "csv" => Some(ExportFormat::Csv),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct BookmarkEntry {
    pub line_index: u64,
    #[serde(default)]
    pub comment: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<ContentAnchor>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "snake_case")]
pub enum WatchState {
    Ready,
    Updating,
    Unavailable,
}

impl WatchState {
    pub fn as_str(self) -> &'static str {
        match self {
            WatchState::Ready => "ready",
            WatchState::Updating => "updating",
            WatchState::Unavailable => "unavailable",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "ready" => WatchState::Ready,
            "updating" => WatchState::Updating,
            _ => WatchState::Unavailable,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct FileWatchStatus {
    pub file_id: String,
    pub session_id: String,
    pub revision: u64,
    pub sequence: u64,
    pub generation: u64,
    pub appended_total: u64,
    pub state: WatchState,
    pub change: String,
    pub raw_line_count: u64,
    pub line_count: u64,
    pub match_count: u64,
    pub display_layout: DisplayLayout,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct FileSnapshot {
    pub file_id: String,
    pub source_id: SourceId,
    pub source_version: SourceVersion,
    /// 显示名称（不含绝对路径；路径仅用于本地打开命令）。
    pub name: String,
    pub size: u64,
    pub line_count: u64,
    pub visible_len: u64,
    pub match_count: u64,
    pub encoding: String,
    pub encoding_label: String,
    pub encoding_source: String,
    pub json_lines: bool,
    pub json_field_paths: Vec<String>,
    pub json_field_values: BTreeMap<String, Vec<String>>,
    pub layers: Vec<LayerDto>,
    pub search: Option<SearchConfigDto>,
    pub revision: u64,
    pub bookmarks: Vec<BookmarkEntry>,
    /// 折叠显示布局（隐藏段数、展开段数、显示行总数与布局修订号）。
    pub display_layout: DisplayLayout,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watch: Option<FileWatchStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub converted_from: Option<crate::invalid_log::ConvertedFromDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceDescriptor {
    pub id: SourceId,
    pub name: String,
    #[serde(default)]
    pub display_root: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceSnapshot {
    pub workspace_revision: u64,
    pub event_sequence: u64,
    pub principal: Principal,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace: Option<WorkspaceDescriptor>,
    pub open_files: Vec<FileSnapshot>,
    pub pending_cli_files: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct RenderSegment {
    /// 字节范围 `[start, end)`（UTF-8 内容）。
    pub start: u64,
    pub end: u64,
    pub style_token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct RowStyleTokens {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct LineRow {
    pub index: u64,
    pub content: String,
    /// 引擎按显示规则计算的可见行渲染段（主题无关 style_token；空数组表示无可高亮段）。
    #[serde(default)]
    pub segments: Vec<RenderSegment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row_style: Option<RowStyleTokens>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct VisibleLines {
    pub rows: Vec<Option<LineRow>>,
    pub session_id: String,
    pub revision: u64,
}

/// 折叠显示布局元数据（宿主权威；展开状态为会话内临时状态）。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct DisplayLayout {
    /// 当前显示行总数（可见行 + 展开的上下文行 + 前导折叠占位行）。
    pub display_len: u64,
    /// 当前可见集合下的连续隐藏段数量（不随展开变化）。
    pub hidden_run_count: u64,
    /// 当前已展开的隐藏段数量。
    pub expanded_run_count: u64,
    /// 布局修订号：每次隐藏段展开状态或计划重置变化时单调递增。
    pub layout_revision: u64,
    /// 当前有效搜索匹配数（受 includeHidden 与已展开段影响，随布局同步）。
    pub search_match_count: u64,
}

/// 附着于真实日志行上的相邻隐藏段折叠控制元数据。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct FoldInfo {
    pub run_start: u64,
    pub run_len: u64,
    pub expanded: bool,
}

/// 显示行：真实日志行（可见行或展开的隐藏上下文行）或前导折叠占位行。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(tag = "kind", rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum DisplayRow {
    Line {
        /// 物理行号（0-based）。
        index: u64,
        content: String,
        #[serde(default)]
        segments: Vec<RenderSegment>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        row_style: Option<RowStyleTokens>,
        /// 可见行在可见结果中的 0-based 虚拟序号；展开的上下文行为 None。
        #[serde(default, skip_serializing_if = "Option::is_none")]
        visual_index: Option<u64>,
        /// 是否为被过滤隐藏、当前临时展开的上下文行。
        #[serde(default)]
        hidden: bool,
        /// 相邻隐藏段折叠控制（折叠/展开的可见锚点行，或前导展开段首行）。
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fold: Option<FoldInfo>,
    },
    FoldPlaceholder {
        run_start: u64,
        run_len: u64,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct DisplayRows {
    pub rows: Vec<Option<DisplayRow>>,
    pub session_id: String,
    pub revision: u64,
    pub layout: DisplayLayout,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct LineByIndex {
    pub index: u64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct SearchPageRow {
    pub rank: u64,
    pub visual_index: i64,
    pub content: String,
    pub hidden: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct DirectoryEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct FolderLogFile {
    pub name: String,
    pub path: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct EncodingOption {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceConfigFile {
    pub path: String,
    pub name: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub layers: Vec<LayerDto>,
    #[serde(default)]
    pub was_open: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceConfigDto {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub last_modified: String,
    #[serde(default)]
    pub files: Vec<WorkspaceConfigFile>,
    #[serde(default)]
    pub active_file_path: Option<String>,
    #[serde(default)]
    pub layers: Option<Vec<LayerDto>>,
    #[serde(default)]
    pub layout: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct CacheConfigDto {
    pub cache_size_mb: u64,
    pub total_bytes: u64,
    pub file_count: usize,
    pub entries: usize,
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct WorkerConfigDto {
    pub max_workers: usize,
    pub cpu_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceSearchMatch {
    pub line: u64,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceSearchFile {
    pub path: String,
    pub name: String,
    pub matches: Vec<WorkspaceSearchMatch>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceSearchResultDto {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
    pub files: Vec<WorkspaceSearchFile>,
    pub total: u64,
    pub truncated: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct ExportContentDto {
    pub content: String,
    pub filename: String,
    pub truncated: bool,
    pub line_count: u64,
    pub format: ExportFormat,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct ReadyItem {
    pub path: String,
    pub file_id: String,
    pub ok: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct StageTiming {
    pub stage: String,
    pub duration_ms: u64,
    #[serde(default)]
    pub file_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct SessionDiagnostic {
    pub file_id: String,
    pub source_id: SourceId,
    pub source_version: SourceVersion,
    pub session_id: String,
    pub revision: u64,
    pub sequence: u64,
    pub visible_len: u64,
    pub match_count: u64,
    pub display_layout: DisplayLayout,
    pub encoding: String,
    pub size: u64,
    pub watch_state: WatchState,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct CacheSourceStats {
    pub memory_hit: u64,
    pub computed: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticsReport {
    pub workspace_revision: u64,
    pub event_sequence: u64,
    pub cache_stats: BTreeMap<String, CacheSourceStats>,
    pub cache_entries: usize,
    pub cache_used_bytes: u64,
    pub cache_capacity_bytes: u64,
    pub cache_evictions: u64,
    pub sessions: Vec<SessionDiagnostic>,
    pub stage_timings: Vec<StageTiming>,
}

// ---------------------------------------------------------------------------
// 命令 / 响应 / 事件
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "rpc/")]
#[serde(tag = "kind", rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum RpcCommand {
    Ping,
    GetSnapshot,
    Ready,
    CliOpenPaths { paths: Vec<String> },
    OpenWorkspace { folder_path: String },
    OpenFile {
        file_id: String,
        path: String,
        #[serde(default)]
        encoding: Option<String>,
    },
    CloseFile { file_id: String },
    ListOpenFiles,
    GetFileInfo { file_id: String },
    SetFileEncoding { file_id: String, encoding: String },
    ListDirectory { path: String },
    ListLogsInFolder { path: String },
    SelectFiles,
    SelectFolder,
    HasNativeDialogs,
    GetPlatform,
    GetEncodings,
    InspectTextFile {
        path: String,
        #[serde(default)]
        encoding: Option<String>,
    },
    ConvertInvalidLog {
        path: String,
        #[serde(default)]
        encoding: Option<String>,
        policy_id: String,
        snapshot: crate::invalid_log::TextInspectionSnapshotDto,
    },
    GetInvalidLogConversion {
        operation_id: String,
    },
    CancelInvalidLogConversion {
        operation_id: String,
    },
    ApplyView {
        file_id: String,
        layers: Vec<LayerDto>,
        #[serde(default)]
        search: Option<SearchConfigDto>,
    },
    SetDecorations {
        file_id: String,
        layers: Vec<LayerDto>,
    },
    Search {
        file_id: String,
        query: String,
        regex: bool,
        case_sensitive: bool,
        whole_word: bool,
        mode: SearchMode,
    },
    ReadVisibleLines {
        file_id: String,
        start_line: u64,
        count: u64,
        #[serde(default)]
        session_id: Option<String>,
        #[serde(default)]
        revision: Option<u64>,
    },
    ReadDisplayRows {
        file_id: String,
        start_row: u64,
        count: u64,
        #[serde(default)]
        session_id: Option<String>,
        #[serde(default)]
        revision: Option<u64>,
        #[serde(default)]
        layout_revision: Option<u64>,
    },
    SetHiddenRunExpanded {
        file_id: String,
        run_start: u64,
        expanded: bool,
    },
    CollapseAllHiddenRuns {
        file_id: String,
    },
    RevealPhysicalLine {
        file_id: String,
        physical_index: u64,
    },
    GetLinesByIndices { file_id: String, indices: Vec<u64> },
    GetSearchMatchIndex { file_id: String, rank: i64 },
    GetSearchMatchPhysical { file_id: String, rank: i64 },
    GetNearestSearchRank {
        file_id: String,
        current_index: i64,
        direction: NavigationDirection,
    },
    GetNearestSearchRankAtPhysical {
        file_id: String,
        physical_index: i64,
        direction: NavigationDirection,
    },
    GetSearchMatchesRange {
        file_id: String,
        start_rank: u64,
        count: u64,
    },
    GetSearchResultsPage {
        file_id: String,
        start_rank: i64,
        count: i64,
    },
    PhysicalToVisualIndex { file_id: String, physical_index: u64 },
    VisualToPhysicalIndex { file_id: String, visual_index: u64 },
    ToggleBookmark { file_id: String, line_index: i64 },
    GetBookmarks { file_id: String },
    ClearBookmarks { file_id: String },
    UpdateBookmarkComment {
        file_id: String,
        line_index: i64,
        comment: String,
    },
    GetNearestBookmarkIndex {
        file_id: String,
        current_index: i64,
        direction: NavigationDirection,
    },
    GetNearestBookmarkPhysical {
        file_id: String,
        physical_index: i64,
        direction: NavigationDirection,
    },
    CheckFileWatch { file_id: String },
    GetLogLevelStats { file_id: String },
    GetWorkspaceState {
        key: String,
        #[serde(default)]
        folder_path: Option<String>,
    },
    PutWorkspaceState {
        #[serde(default)]
        folder_path: Option<String>,
        key: String,
        value: String,
    },
    GetWorkspaceFiles {
        #[serde(default)]
        folder_path: Option<String>,
    },
    PutWorkspaceFiles {
        #[serde(default)]
        folder_path: Option<String>,
        files: Vec<Value>,
    },
    RemoveWorkspaceFile {
        #[serde(default)]
        folder_path: Option<String>,
        path: String,
    },
    SaveWorkspaceConfig {
        folder_path: String,
        config: WorkspaceConfigDto,
    },
    LoadWorkspaceConfig { folder_path: String },
    GetCacheConfig,
    SetCacheConfig { cache_size_mb: u64 },
    ClearCache,
    GetWorkerConfig,
    SetWorkerConfig { max_workers: usize },
    ExportVisibleContent {
        file_id: String,
        format: ExportFormat,
        include_line_numbers: bool,
    },
    ExportLogs {
        file_id: String,
        output_path: String,
        format: ExportFormat,
        include_line_numbers: bool,
    },
    SearchWorkspace {
        root: String,
        query: String,
        regex: bool,
        case_sensitive: bool,
        whole_word: bool,
        max_results: u64,
    },
    GetLayerRegistry,
    GetUiWidgets,
    GetWidgetData { type_id: String },
    ReloadPlugins,
    GetDiagnostics,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "rpc/")]
#[serde(tag = "kind", rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum RpcResult {
    Pong {
        version: String,
        protocol_version: u32,
    },
    Ack {
        ok: bool,
    },
    Snapshot {
        snapshot: WorkspaceSnapshot,
    },
    OpenFiles {
        file_ids: Vec<String>,
    },
    FileInfo {
        file: FileSnapshot,
    },
    DirectoryEntries {
        entries: Vec<DirectoryEntry>,
    },
    FolderFiles {
        files: Vec<FolderLogFile>,
    },
    SelectedFiles {
        paths: Vec<String>,
    },
    FolderSelection {
        path: String,
    },
    Platform {
        platform: String,
        version: String,
        native_dialogs: bool,
    },
    EncodingOptions {
        encodings: Vec<EncodingOption>,
    },
    VisibleLines {
        lines: VisibleLines,
    },
    DisplayRows {
        lines: DisplayRows,
    },
    DisplayLayout {
        layout: DisplayLayout,
    },
    RevealLine {
        display_index: i64,
        layout: DisplayLayout,
    },
    LinesByIndices {
        rows: Vec<LineByIndex>,
    },
    SearchMatchIndex {
        visual_index: i64,
    },
    SearchMatchPhysical {
        physical_index: i64,
    },
    SearchRank {
        rank: i64,
    },
    SearchRanks {
        ranks: Vec<u64>,
    },
    SearchPage {
        rows: Vec<SearchPageRow>,
    },
    VisualIndex {
        visual_index: u64,
    },
    PhysicalIndex {
        physical_index: i64,
    },
    Bookmarks {
        bookmarks: Vec<BookmarkEntry>,
    },
    NearestBookmarkIndex {
        visual_index: i64,
    },
    NearestBookmarkPhysical {
        physical_index: i64,
    },
    FileWatch {
        status: FileWatchStatus,
    },
    LogLevelStats {
        stats: BTreeMap<String, u64>,
    },
    WorkspaceValue {
        value: Option<String>,
    },
    WorkspaceFiles {
        files: Vec<Value>,
    },
    WorkspaceConfig {
        config: Option<WorkspaceConfigDto>,
    },
    CacheConfig {
        config: CacheConfigDto,
    },
    WorkerConfig {
        config: WorkerConfigDto,
    },
    ExportContent {
        export: ExportContentDto,
    },
    ExportLogs {
        success: bool,
        #[serde(default)]
        path: Option<String>,
    },
    WorkspaceSearch {
        result: WorkspaceSearchResultDto,
    },
    Registry {
        entries: Vec<Value>,
    },
    Widgets {
        widgets: Vec<Value>,
    },
    WidgetData {
        data: Value,
    },
    Diagnostics {
        report: DiagnosticsReport,
    },
    TextInspection {
        inspection: crate::invalid_log::TextInspectionDto,
    },
    ConversionStarted {
        operation: crate::invalid_log::ConversionOperationDto,
    },
    ConversionOperation {
        operation: Option<crate::invalid_log::ConversionOperationDto>,
    },
    Ready {
        results: Vec<ReadyItem>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct RpcRequest {
    pub request_id: String,
    #[serde(default)]
    pub expected_revision: Option<u64>,
    pub command: RpcCommand,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct RpcCancel {
    pub request_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct RpcSubscribe {
    pub request_id: String,
    #[serde(default)]
    pub since_sequence: Option<u64>,
    #[serde(default)]
    pub file_ids: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "rpc/")]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    Request(RpcRequest),
    Cancel(RpcCancel),
    Subscribe(RpcSubscribe),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "rpc/")]
#[serde(tag = "status", rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum RpcResponse {
    Ok {
        request_id: String,
        workspace_revision: u64,
        result: RpcResult,
    },
    Err {
        request_id: String,
        error: RpcError,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "rpc/")]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum RpcEventKind {
    FileLoaded {
        file: FileSnapshot,
        /// 本地 UI 事件专用：仅用于打开后的本地会话/CLI 路径映射，不作为可共享领域字段。
        #[serde(default, skip_serializing_if = "Option::is_none")]
        local_path: Option<String>,
    },
    FileClosed { file_id: String },
    PipelineFinished {
        file_id: String,
        visible_len: u64,
        match_count: u64,
        revision: u64,
        display_layout: DisplayLayout,
    },
    StatsFinished {
        file_id: String,
        stats: BTreeMap<String, LayerStatsDto>,
    },
    OperationStarted { file_id: String, operation: String },
    OperationProgress {
        file_id: String,
        operation: String,
        percent: u32,
    },
    OperationError {
        file_id: String,
        operation: String,
        error: RpcError,
    },
    OperationStatusChanged {
        file_id: String,
        status: String,
        percent: u32,
    },
    FileWatchUpdated { status: FileWatchStatus },
    WorkspaceOpened {
        workspace: WorkspaceDescriptor,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        local_path: Option<String>,
    },
    PendingFilesCount { count: usize },
    BookmarksChanged {
        file_id: String,
        bookmarks: Vec<BookmarkEntry>,
    },
    WorkspaceChanged { snapshot: WorkspaceSnapshot },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "rpc/")]
#[serde(rename_all = "camelCase")]
pub struct RpcEvent {
    pub sequence: u64,
    pub workspace_revision: u64,
    pub event: RpcEventKind,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export_to = "rpc/")]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    Response(RpcResponse),
    Event(RpcEvent),
}

impl RpcResponse {
    pub fn ok(request_id: impl Into<String>, workspace_revision: u64, result: RpcResult) -> Self {
        RpcResponse::Ok {
            request_id: request_id.into(),
            workspace_revision,
            result,
        }
    }

    pub fn err(request_id: impl Into<String>, error: RpcError) -> Self {
        RpcResponse::Err {
            request_id: request_id.into(),
            error,
        }
    }

    pub fn request_id(&self) -> &str {
        match self {
            RpcResponse::Ok { request_id, .. } | RpcResponse::Err { request_id, .. } => request_id,
        }
    }
}

impl From<RpcErrorCode> for RpcError {
    fn from(code: RpcErrorCode) -> Self {
        Self::new(code, format!("{:?}", code))
    }
}

impl RpcRequest {
    pub fn new(request_id: impl Into<String>, command: RpcCommand) -> Self {
        Self {
            request_id: request_id.into(),
            expected_revision: None,
            command,
        }
    }
}

// 便于测试/生成使用：默认协议版本常量。
pub fn protocol_version() -> u32 {
    RPC_PROTOCOL_VERSION
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::RpcError;

    #[test]
    fn client_and_server_frames_round_trip_without_nested_json_strings() {
        let request = ClientMessage::Request(RpcRequest {
            request_id: "req-1".into(),
            expected_revision: Some(7),
            command: RpcCommand::ReadVisibleLines {
                file_id: "f1".into(),
                start_line: 10,
                count: 50,
                session_id: Some("sess-1".into()),
                revision: Some(3),
            },
        });
        let json = serde_json::to_string(&request).unwrap();
        assert!(json.contains("\"type\":\"request\""));
        assert!(json.contains("\"startLine\":10"));
        assert!(!json.contains("\\\""), "payload must not be JSON-string encoded");
        let parsed: ClientMessage = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, request);

        let response = ServerMessage::Response(RpcResponse::ok(
            "req-1",
            8,
            RpcResult::VisibleLines {
                lines: VisibleLines {
                    rows: vec![Some(LineRow {
                        index: 10,
                        content: "hello".into(),
                        segments: Vec::new(),
                        row_style: None,
                    })],
                    session_id: "sess-1".into(),
                    revision: 3,
                },
            },
        ));
        let encoded = serde_json::to_string(&response).unwrap();
        let parsed: ServerMessage = serde_json::from_str(&encoded).unwrap();
        assert_eq!(parsed, response);
    }

    #[test]
    fn stats_finished_event_round_trips_with_camel_case() {
        let event = ServerMessage::Event(RpcEvent {
            sequence: 9,
            workspace_revision: 4,
            event: RpcEventKind::StatsFinished {
                file_id: "f1".into(),
                stats: BTreeMap::from([(
                    "l1".into(),
                    LayerStatsDto {
                        count: 3,
                        distribution: vec![1.0, 0.5],
                    },
                )]),
            },
        });
        let value = serde_json::to_value(&event).unwrap();
        assert_eq!(value["event"]["kind"], "statsFinished");
        assert_eq!(value["event"]["fileId"], "f1");
        assert_eq!(value["event"]["stats"]["l1"]["count"], 3);
        assert_eq!(value["event"]["stats"]["l1"]["distribution"][0], 1.0);
        let parsed: ServerMessage = serde_json::from_value(value).unwrap();
        assert_eq!(parsed, event);
    }

    #[test]
    fn event_frames_use_camel_case_discriminators_and_fields() {
        let event = ServerMessage::Event(RpcEvent {
            sequence: 4,
            workspace_revision: 2,
            event: RpcEventKind::OperationProgress {
                file_id: "f1".into(),
                operation: "search".into(),
                percent: 50,
            },
        });
        let value = serde_json::to_value(&event).unwrap();
        assert_eq!(value["type"], "event");
        assert_eq!(value["event"]["kind"], "operationProgress");
        assert_eq!(value["event"]["fileId"], "f1");
        assert_eq!(value["event"]["percent"], 50);
        let parsed: ServerMessage = serde_json::from_value(value).unwrap();
        assert_eq!(parsed, event);
    }

    #[test]
    fn cancel_and_subscribe_frames_round_trip() {
        let cancel = ClientMessage::Cancel(RpcCancel {
            request_id: "req-9".into(),
        });
        let subscribe = ClientMessage::Subscribe(RpcSubscribe {
            request_id: "sub-1".into(),
            since_sequence: Some(12),
            file_ids: Some(vec!["f1".into()]),
        });
        let c: ClientMessage =
            serde_json::from_str(&serde_json::to_string(&cancel).unwrap()).unwrap();
        let s: ClientMessage =
            serde_json::from_str(&serde_json::to_string(&subscribe).unwrap()).unwrap();
        assert_eq!(c, cancel);
        assert_eq!(s, subscribe);
    }

    #[test]
    fn error_response_has_structured_error() {
        let response = ServerMessage::Response(RpcResponse::err(
            "req-2",
            RpcError::stale("source version changed")
                .with_request_id("req-2")
                .with_context("fileId", "f1"),
        ));
        let value = serde_json::to_value(&response).unwrap();
        assert_eq!(value["type"], "response");
        assert_eq!(value["status"], "err");
        assert_eq!(value["error"]["code"], "stale");
        assert_eq!(value["error"]["requestId"], "req-2");
        assert_eq!(value["error"]["context"]["fileId"], "f1");
    }

    #[test]
    fn format_and_watch_helpers_round_trip_strings() {
        assert_eq!(ExportFormat::parse("CSV"), Some(ExportFormat::Csv));
        assert_eq!(ExportFormat::Csv.as_str(), "csv");
        assert_eq!(SearchMode::parse("filter"), Some(SearchMode::Filter));
        assert_eq!(WatchState::parse("updating"), WatchState::Updating);
        assert_eq!(NavigationDirection::Prev.as_str(), "prev");
    }
}
