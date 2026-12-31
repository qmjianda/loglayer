//! 本地主机状态：会话、工作区文档、书签与版本化查询结果。

use crate::access::AccessPolicy;
use crate::cache::PlanCache;
use crate::conversion::{converted_from_to_dto, ConversionService};
use crate::export_view::FILE_VIEW_UNAVAILABLE;
use loglayer_protocol::{
    BookmarkEntry, CacheSourceStats, ContentAnchor, FileSnapshot, FileWatchStatus, LayerDto,
    LayerStatsDto, Principal, RpcError, RpcEvent, RpcEventKind, SearchConfigDto, SearchMode,
    SourceId, SourceVersion, StageTiming, WatchState, WorkspaceDescriptor, WorkspaceSnapshot,
};
use loglayer_core::anchor::{
    anchor_for_line as core_anchor_for_line, resolve_anchor, AnchorRecord, AnchorResolution,
};
use loglayer_core::bitmap::LineBitmap;
use loglayer_core::cancel::CancelToken;
use loglayer_core::compressed::{is_gzip_path, materialize_gzip};
use loglayer_core::display::DisplayState;
use loglayer_core::json_data::{detect_json_lines, JsonLinesInfo};
use loglayer_core::layers::{LayerSpec, SearchConfig, TransformPlan};
use loglayer_core::plan::{PlanResult, ENGINE_VERSION};
use loglayer_core::render::{render_line_with_plan, RenderLayer, RenderPlan};
use loglayer_core::source::SourceFile;
use loglayer_core::stats::StatsInputKey;
use loglayer_core::text_validation::{self, ConvertedFromMetadata};
use loglayer_core::time_index::{empty_time_summary_cache, TimeSummaryCache};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::broadcast;

pub const DEFAULT_CACHE_MB: u64 = 2048;

/// 将工作区/文件路径归一为绝对词法路径（展开 `.`/`..` 但不解析符号链接），
/// 与旧 Python `os.path.abspath` 一致，确保等价路径共享同一内存文档缓存与磁盘键。
fn normalize_absolute_path(path: PathBuf) -> PathBuf {
    let absolute = if path.is_absolute() {
        path
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(&path))
            .unwrap_or(path)
    };
    let mut normalized = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    normalized
}
/// 工作区文档 schema 版本；升级时在 normalize 中迁移旧结构。
pub const WORKSPACE_DOC_VERSION: u32 = 2;
/// 内存工作区文档缓存上限（按最近使用顺序保留的根数量）。
const MAX_CACHED_WORKSPACES: usize = 32;

#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
pub struct WorkspaceDoc {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub kv: BTreeMap<String, String>,
    #[serde(default)]
    pub files: Vec<Value>,
}

/// 有界 LRU 工作区文档缓存：按最近使用顺序保留最多 `max_entries` 个根。
/// 缓存只是磁盘文档的加速层，淘汰后下次访问会从 `.loglayer/workspace.json` 重新加载。
struct WorkspaceCache {
    docs: HashMap<PathBuf, WorkspaceDoc>,
    recent: VecDeque<PathBuf>,
    max_entries: usize,
}

impl WorkspaceCache {
    fn new(max_entries: usize) -> Self {
        Self {
            docs: HashMap::new(),
            recent: VecDeque::new(),
            max_entries: max_entries.max(1),
        }
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.docs.len()
    }

    #[cfg(test)]
    fn contains_key(&self, root: &Path) -> bool {
        self.docs.contains_key(root)
    }

    fn touch(&mut self, root: &Path) {
        if let Some(position) = self.recent.iter().position(|entry| entry == root) {
            self.recent.remove(position);
        }
        self.recent.push_back(root.to_path_buf());
    }

    fn get_or_load<F>(&mut self, root: &Path, load: F) -> &mut WorkspaceDoc
    where
        F: FnOnce(&Path) -> WorkspaceDoc,
    {
        if self.docs.contains_key(root) {
            self.touch(root);
        } else {
            let doc = load(root);
            self.docs.insert(root.to_path_buf(), doc);
            self.recent.push_back(root.to_path_buf());
            // 新插入的根位于队尾，超限时从队首淘汰最久未使用的旧根。
            while self.docs.len() > self.max_entries {
                let Some(oldest) = self.recent.pop_front() else {
                    break;
                };
                self.docs.remove(&oldest);
            }
        }
        self.docs
            .get_mut(root)
            .expect("workspace doc must exist after load")
    }
}

fn default_version() -> u32 {
    WORKSPACE_DOC_VERSION
}

#[derive(Debug, Clone)]
pub struct StatsCacheEntry {
    pub key: StatsInputKey,
    pub stats: BTreeMap<String, LayerStatsDto>,
}

pub struct Session {
    pub instance_id: String,
    pub source: Arc<SourceFile>,
    pub source_path: PathBuf,
    pub compressed: bool,
    pub converted_from: Option<ConvertedFromMetadata>,
    json_info: JsonLinesInfo,
    layers: Vec<LayerSpec>,
    layers_json: String,
    /// 显示规则解析后的渲染层（与 layers_json 同步，仅对可见行求值）。
    render_layers: Vec<RenderLayer>,
    /// 视图级预编译渲染计划（含 `json_lines` 自动结构化）；随图层/json_lines 同步重建。
    render_plan: Arc<RenderPlan>,
    /// 视图级预编译变换计划；随图层同步重建。
    transform_plan: Arc<TransformPlan>,
    pub search_config: Option<SearchConfig>,
    pub result: Arc<PlanResult>,
    /// 有效搜索匹配集：include_hidden=false 且仅高亮模式时收敛到可见行 + 已展开隐藏段。
    pub effective_matches: Arc<LineBitmap>,
    /// 折叠显示模型与临时展开状态（不持久化；计划/源变化时重置）。
    pub display: DisplayState,
    /// 日志级别统计缓存：键为（源 generation, size），版本变化或清缓存后失效。
    pub level_stats_cache: Option<((u64, u64), BTreeMap<String, u64>)>,
    /// 同会话级别统计单飞去重锁：并发请求只允许一个扫描执行，其余等待并复用缓存。
    pub level_stats_lock: Arc<tokio::sync::Mutex<()>>,
    pub time_summaries: TimeSummaryCache,
    pub bookmarks: BTreeMap<u64, String>,
    /// 书签内容锚点（按书签行号索引，保存源版本/字节范围/引文哈希/上下文）。
    pub bookmark_anchors: BTreeMap<u64, ContentAnchor>,
    pub revision: u64,
    pub sequence: u64,
    pub generation: u64,
    pub watch_generation: u64,
    pub appended_total: u64,
    pub watch_state: WatchState,
    pub watch_change: String,
    pub last_size: u64,
    pub last_mtime_ns: i128,
    /// 文件状态变更时间（Unix ctime）；同大小同 mtime 原地改写检测依赖该字段。
    pub last_ctime_ns: i128,
    pub file_dev: u64,
    pub file_ino: u64,
    /// 会话内请求栅栏：新查询递增并取消旧任务，提交时校验。
    pub job_seq: u64,
    /// 统计任务栅栏：视图/装饰层/源变化时递增，过期统计结果丢弃。
    pub stats_seq: u64,
    /// 当前统计任务的协作式取消令牌；新触发/关闭/替换/Stale 时取消并取走。
    pub stats_cancel: Option<CancelToken>,
    /// 最近一次被接受发布的统计结果缓存（源身份/输入键 + 小载荷）；关闭/替换/Stale 清空。
    pub stats_cache: Option<StatsCacheEntry>,
    pub active_cancel: Option<CancelToken>,
    pub watch_job_seq: u64,
    pub watch_cancel: Option<CancelToken>,
    /// 最近一次经有界前缀指纹确认的“纯追加”磁盘元数据缓存：
    /// 仅用于追加窗口内避免每次热读重复采样，源刷新/编码提交后清空。
    pub verified_append_meta: Option<crate::watch::WatchMeta>,
}

/// 热路径读取前的轻量源基线判定结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceBaselineState {
    /// 磁盘元数据与会话基线一致（或压缩派生源等不可变快照）。
    Current,
    /// 磁盘仅尾部追加且旧前缀指纹未变：旧快照仍是新文件的一致前缀，可继续安全读取。
    SafeAppend,
    /// 文件被替换、截断或原地改写，旧索引与磁盘字节不再一致，读取需等待监视刷新。
    Stale,
}

/// 热路径内容读取/派生计算/快照读取的共享源基线栅栏：
/// 磁盘文件被替换/截断/原地改写后，在监视刷新提交新版本前拒绝基于旧索引读取新字节的混合/陈旧视图；
/// 纯追加且旧前缀未改写时旧快照仍是新文件的一致前缀，继续可读。
pub(crate) fn ensure_source_baseline_for_read(
    session: &mut Session,
    file_id: &str,
) -> Result<(), RpcError> {
    if session.source_baseline_state() == SourceBaselineState::Stale {
        return Err(RpcError::stale("source snapshot changed")
            .with_context("fileId", file_id)
            .with_context("reason", FILE_VIEW_UNAVAILABLE));
    }
    Ok(())
}

impl Session {
    /// 只读访问当前视图的变换图层（供宿主/监视快照克隆与统计使用）。
    pub(crate) fn layers(&self) -> &[LayerSpec] {
        &self.layers
    }

    pub(crate) fn layers_json(&self) -> &str {
        &self.layers_json
    }

    pub(crate) fn render_plan(&self) -> &Arc<RenderPlan> {
        &self.render_plan
    }

    pub(crate) fn transform_plan(&self) -> &Arc<TransformPlan> {
        &self.transform_plan
    }

    /// 受控更新图层状态：解析渲染层并原子重建渲染/变换计划（CommitPlan/SetDecorations 共用）。
    pub(crate) fn install_layers(&mut self, layers: Vec<LayerSpec>, layers_json: String) {
        let render_layers = parse_render_layers_from_json(&layers_json);
        self.layers = layers;
        self.layers_json = layers_json;
        self.render_layers = render_layers;
        self.refresh_render_plans();
    }

    /// 受控更新 json_lines 检测信息；仅当 `is_json_lines` 变化时重建渲染计划（编码切换/watch 共用）。
    pub(crate) fn set_json_info(&mut self, json_info: JsonLinesInfo) {
        let changed = self.json_info.is_json_lines != json_info.is_json_lines;
        self.json_info = json_info;
        if changed {
            self.render_plan = Arc::new(RenderPlan::compile(
                &self.render_layers,
                self.json_info.is_json_lines,
            ));
        }
    }

    /// 按当前私有渲染输入重建两计划（构造/测试辅助/审计使用）。
    pub(crate) fn refresh_render_plans(&mut self) {
        self.transform_plan = Arc::new(TransformPlan::compile(&self.layers));
        self.render_plan = Arc::new(RenderPlan::compile(
            &self.render_layers,
            self.json_info.is_json_lines,
        ));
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
            cutoff_bytes: self.source.cutoff_bytes,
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
            include_hidden: cfg.include_hidden,
        })
    }

    pub fn anchor_for_line(&self, line: u64) -> Option<ContentAnchor> {
        let record = core_anchor_for_line(&self.source, line)?;
        Some(anchor_protocol_from_record(
            &self.source_id(),
            &self.source_version(),
            &record,
            false,
        ))
    }

    pub fn valid_bookmark_index(&self, line_index: i64) -> Option<u64> {
        if line_index < 0 {
            return None;
        }
        let line = line_index as u64;
        (line < self.source.line_count()).then_some(line)
    }

    /// 书签锚点重定位后的实际物理行号；精确/悬空锚点保持原存储行号。
    pub(crate) fn resolved_bookmark_line(&self, stored_line: u64) -> u64 {
        let Some(existing) = self.bookmark_anchors.get(&stored_line) else {
            return stored_line;
        };
        let record = anchor_record_from_protocol(existing);
        match resolve_anchor(self.source.data(), &record) {
            AnchorResolution::Relocated { byte_start, .. } => self
                .source
                .line_of_byte_offset(byte_start)
                .unwrap_or(stored_line),
            _ => stored_line,
        }
    }

    /// 将调用方给出的当前（可能已重定位）行号映射回书签存储键：
    /// 直接键仅在其解析后仍指向该行时可用，否则查找锚点重定位到该行的键。
    pub fn bookmark_key_for_line(&self, line_index: u64) -> Option<u64> {
        if self.bookmarks.contains_key(&line_index)
            && self.resolved_bookmark_line(line_index) == line_index
        {
            return Some(line_index);
        }
        let line_count = self.source.line_count();
        let mut keys: Vec<u64> = self
            .bookmarks
            .keys()
            .copied()
            .filter(|&key| key < line_count)
            .collect();
        keys.sort_unstable();
        keys.into_iter()
            .find(|&key| self.resolved_bookmark_line(key) == line_index)
    }

    /// 新书签插入前释放目标行键：若该键属于已重定位到其他行的书签，
    /// 将其迁移到解析后的物理行并刷新锚点，避免覆盖/误删旧书签。
    pub fn prepare_bookmark_insert(&mut self, line_index: u64) -> bool {
        if !self.bookmarks.contains_key(&line_index) {
            return true;
        }
        let Some(existing) = self.bookmark_anchors.get(&line_index).cloned() else {
            return false;
        };
        let record = anchor_record_from_protocol(&existing);
        let AnchorResolution::Relocated { byte_start, .. } =
            resolve_anchor(self.source.data(), &record)
        else {
            return false;
        };
        let Some(new_line) = self.source.line_of_byte_offset(byte_start) else {
            return false;
        };
        if new_line == line_index || self.bookmarks.contains_key(&new_line) {
            return false;
        }
        let comment = self.bookmarks.remove(&line_index).unwrap_or_default();
        self.bookmarks.insert(new_line, comment);
        self.bookmark_anchors.remove(&line_index);
        if let Some(anchor) = self.anchor_for_line(new_line) {
            self.bookmark_anchors.insert(new_line, anchor);
        } else {
            self.bookmark_anchors.remove(&new_line);
        }
        true
    }

    pub fn bookmarks_dto(&self) -> Vec<BookmarkEntry> {
        let data = self.source.data();
        let line_count = self.source.line_count();
        let source_id = self.source_id();
        let source_version = self.source_version();
        self.bookmarks
            .iter()
            .filter(|(line, _)| **line < line_count)
            .map(|(line, comment)| {
                let mut resolved_line = *line;
                let anchor = match self.bookmark_anchors.get(line) {
                    Some(existing) => {
                        let record = anchor_record_from_protocol(existing);
                        match resolve_anchor(data, &record) {
                            AnchorResolution::Exact { .. } => {
                                let mut anchor = existing.clone();
                                anchor.dangling = false;
                                Some(anchor)
                            }
                            AnchorResolution::Relocated { byte_start, byte_end } => {
                                resolved_line = self
                                    .source
                                    .line_of_byte_offset(byte_start)
                                    .unwrap_or(*line);
                                let mut anchor = existing.clone();
                                anchor.byte_start = byte_start;
                                anchor.byte_end = byte_end;
                                anchor.dangling = false;
                                Some(anchor)
                            }
                            AnchorResolution::Dangling => {
                                let mut anchor = existing.clone();
                                anchor.dangling = true;
                                Some(anchor)
                            }
                        }
                    }
                    None => core_anchor_for_line(&self.source, *line).map(|record| {
                        anchor_protocol_from_record(
                            &source_id,
                            &source_version,
                            &record,
                            false,
                        )
                    }),
                };
                BookmarkEntry {
                    line_index: resolved_line,
                    comment: comment.clone(),
                    anchor,
                }
            })
            .collect()
    }

    /// 热路径读取的轻量源基线栅栏：
    /// 常驻路径仅做一次 O(1) 元数据 stat 比较（不读取/哈希文件内容）；
    /// 仅在元数据已变化时才对旧前缀做一次有界（≤512KiB 采样）指纹校验，
    /// 以区分“安全追加”（旧快照仍是新文件的一致前缀）与替换/截断/原地改写，
    /// 并按磁盘元数据缓存安全追加结果，避免追加窗口内重复采样。
    pub fn source_baseline_state(&mut self) -> SourceBaselineState {
        if self.compressed {
            // gzip 会话读取受管解压派生副本，不随源路径原地字节变化而漂移。
            return SourceBaselineState::Current;
        }
        let baseline_unknown = self.last_size == 0
            && self.last_mtime_ns == 0
            && self.last_ctime_ns == 0
            && self.file_dev == 0
            && self.file_ino == 0;
        if baseline_unknown {
            return SourceBaselineState::Current;
        }
        let Ok(meta) = crate::watch::read_meta(&self.source_path) else {
            // 路径暂时不可访问时旧 mmap 快照仍是稳定的最后版本（由 CheckFileWatch 标记 unavailable）。
            return SourceBaselineState::Current;
        };
        let meta_same = meta.size == self.last_size
            && meta.mtime_ns == self.last_mtime_ns
            && meta.ctime_ns == self.last_ctime_ns
            && meta.dev == self.file_dev
            && meta.ino == self.file_ino;
        if meta_same {
            return SourceBaselineState::Current;
        }
        if self.verified_append_meta == Some(meta) {
            return SourceBaselineState::SafeAppend;
        }
        let same_identity = meta.dev == self.file_dev && meta.ino == self.file_ino;
        if same_identity && meta.size > self.source.size {
            let prefix_ok = self
                .source
                .prefix_matches_fingerprint(self.source.size, self.source.content_fingerprint());
            if prefix_ok {
                self.verified_append_meta = Some(meta);
                return SourceBaselineState::SafeAppend;
            }
        }
        if let Some(token) = self.stats_cancel.take() {
            token.cancel();
        }
        self.stats_cache = None;
        SourceBaselineState::Stale
    }

    pub fn watch_status(&self, file_id: &str) -> FileWatchStatus {
        let state_label = if self.compressed {
            WatchState::Unavailable
        } else {
            self.watch_state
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
            display_layout: self.display_layout(),
            size: self.source.size,
        }
    }

    pub fn to_file_snapshot(&self, file_id: &str) -> FileSnapshot {
        self.to_file_snapshot_with_stale_source(file_id, false)
    }

    /// 构造文件快照；`source_stale=true` 时磁盘源已被外部改写/替换但尚未刷新，
    /// 不得基于当前映射解析书签锚点（会把旧书签误重定位到新字节），
    /// 改为保留旧存储行并标记锚点悬空，待监视刷新后按新版本重新解析。
    pub fn to_file_snapshot_with_stale_source(
        &self,
        file_id: &str,
        source_stale: bool,
    ) -> FileSnapshot {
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
            bookmarks: if source_stale {
                self.bookmarks_dto_stale_fallback()
            } else {
                self.bookmarks_dto()
            },
            display_layout: self.display_layout(),
            watch: Some(self.watch_status(file_id)),
            converted_from: self
                .converted_from
                .as_ref()
                .map(converted_from_to_dto),
        }
    }

    /// 陈旧源快照中的书签 DTO：不使用当前映射解析锚点，仅保留旧行号并将已有锚点标记悬空。
    fn bookmarks_dto_stale_fallback(&self) -> Vec<BookmarkEntry> {
        let line_count = self.source.line_count();
        self.bookmarks
            .iter()
            .filter(|(line, _)| **line < line_count)
            .map(|(line, comment)| {
                let anchor = self.bookmark_anchors.get(line).map(|existing| {
                    let mut anchor = existing.clone();
                    anchor.dangling = true;
                    anchor
                });
                BookmarkEntry {
                    line_index: *line,
                    comment: comment.clone(),
                    anchor,
                }
            })
            .collect()
    }

    pub fn visible_len(&self) -> u64 {
        self.result.visible_len
    }

    pub fn match_len(&self) -> usize {
        self.effective_matches.len()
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

    /// 过滤视图下的可视行索引 -> 物理行号逆变换；越界返回 -1。
    /// 无过滤视图可视索引与物理行号一致（0-based），越界返回 -1。
    pub fn visual_to_physical(&self, visual: u64) -> i64 {
        match &self.result.visible {
            Some(visible) => visible
                .select(visual)
                .map(|physical| physical as i64)
                .unwrap_or(-1),
            None => {
                if visual < self.source.line_count() {
                    visual as i64
                } else {
                    -1
                }
            }
        }
    }

    pub fn search_match_rank_to_visual(&self, rank: i64) -> i64 {
        if rank < 0 {
            return -1;
        }
        let Some(physical) = self.effective_matches.select(rank as u64) else {
            return -1;
        };
        self.physical_to_visual(physical) as i64
    }

    pub fn nearest_search_rank(&self, current_index: i64, direction: &str) -> i64 {
        let matches = &self.effective_matches;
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
        let mut out: Vec<Value> = Vec::with_capacity(expected);
        if self.result.visible.is_none() {
            let window = self.source.read_physical_window(start, expected);
            for (offset, content) in window.into_iter().enumerate() {
                let physical = start + offset as u64;
                match content {
                    Some(raw) => {
                        let text = format_view_line_with_plan(
                            &raw,
                            self.transform_plan().as_ref(),
                            RENDER_LINE_MAX_BYTES,
                            true,
                        );
                        out.push(self.rendered_line_json(physical, text));
                    }
                    None => out.push(Value::Null),
                }
            }
        } else {
            let visible = self.result.visible.as_ref().unwrap();
            let mut slots: Vec<Option<u64>> = Vec::with_capacity(expected);
            let mut physicals: Vec<u64> = Vec::with_capacity(expected);
            for visual in start..end {
                let selected = visible.select(visual);
                slots.push(selected);
                if let Some(physical) = selected {
                    physicals.push(physical);
                }
            }
            let mut raws = self.source.read_physical_lines(&physicals).into_iter();
            for slot in slots {
                let Some(physical) = slot else {
                    out.push(Value::Null);
                    continue;
                };
                let raw = raws.next().flatten();
                match raw {
                    Some(raw) => {
                        let text = format_view_line_with_plan(
                            &raw,
                            self.transform_plan().as_ref(),
                            RENDER_LINE_MAX_BYTES,
                            true,
                        );
                        out.push(self.rendered_line_json(physical, text));
                    }
                    None => out.push(Value::Null),
                }
            }
        }
        out
    }

    fn rendered_line_json(&self, physical: u64, text: String) -> Value {
        let rendered = render_line_with_plan(physical, &text, self.render_plan().as_ref());
        let segments: Vec<Value> = rendered
            .segments
            .into_iter()
            .map(|segment| {
                json!({
                    "start": segment.start,
                    "end": segment.end,
                    "styleToken": segment.style_token,
                })
            })
            .collect();
        let mut row = json!({
            "index": physical,
            "content": text,
            "segments": segments,
        });
        if let Some(style) = rendered.row_style {
            let mut style_obj = serde_json::Map::new();
            if let Some(token) = style.background_token {
                style_obj.insert("backgroundToken".into(), json!(token));
            }
            if let Some(token) = style.color_token {
                style_obj.insert("colorToken".into(), json!(token));
            }
            if !style_obj.is_empty() {
                row["rowStyle"] = Value::Object(style_obj);
            }
        }
        row
    }

    pub fn read_lines_by_indices(&self, indices: &[u64]) -> Vec<Value> {
        let picked: Vec<u64> = indices.iter().take(100).copied().collect();
        if picked.is_empty() {
            return Vec::new();
        }
        let raws = self.source.read_physical_lines(&picked);
        let mut out = Vec::new();
        for (idx, raw) in picked.into_iter().zip(raws) {
            if let Some(raw) = raw {
                let text = format_view_line_with_plan(
                    &raw,
                    self.transform_plan().as_ref(),
                    PREVIEW_LINE_MAX_BYTES,
                    false,
                );
                out.push(json!({"index": idx, "text": text}));
            }
        }
        out
    }

    pub fn search_results_page(&self, start_rank: i64, count: i64) -> Vec<Value> {
        let matches = &self.effective_matches;
        if start_rank < 0 || count <= 0 {
            return Vec::new();
        }
        let start = start_rank as u64;
        let limit = (count as u64).min(200);
        let end = start.saturating_add(limit).min(matches.count());
        let mut entries: Vec<(u64, u64)> = Vec::new();
        for rank in start..end {
            if let Some(physical) = matches.select(rank) {
                entries.push((rank, physical));
            }
        }
        let physicals: Vec<u64> = entries.iter().map(|&(_, physical)| physical).collect();
        let raws = self.source.read_physical_lines(&physicals);
        let mut rows = Vec::with_capacity(entries.len());
        for ((rank, physical), raw) in entries.into_iter().zip(raws) {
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
            let content = match raw {
                Some(raw) => format_view_line_with_plan(
                    &raw,
                    self.transform_plan().as_ref(),
                    RENDER_LINE_MAX_BYTES,
                    true,
                ),
                None => String::new(),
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

    pub fn bookmark_nearest_visual(&self, current_index: i64, direction: &str) -> i64 {
        if self.bookmarks.is_empty() {
            return -1;
        }
        let line_count = self.source.line_count();
        let mut keys: Vec<u64> = self
            .bookmarks
            .keys()
            .copied()
            .map(|key| self.resolved_bookmark_line(key))
            .filter(|&idx| idx < line_count)
            .collect();
        keys.sort_unstable();
        keys.dedup();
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

/// 进行中的异步打开任务：用于 `CloseFile`/重复打开时取消并阻止迟到提交。
pub struct PendingOpen {
    pub request_id: String,
    pub cancel: CancelToken,
}

pub struct AppState {
    pub sessions: Mutex<HashMap<String, Arc<Mutex<Session>>>>,
    pub pending_opens: Mutex<HashMap<String, PendingOpen>>,
    pub workspace_dir: Mutex<Option<PathBuf>>,
    workspaces: Mutex<WorkspaceCache>,
    pub cache_size_mb: Mutex<u64>,
    pub max_workers: Mutex<usize>,
    pub plan_cache: Mutex<PlanCache>,
    pub access_policy: Mutex<AccessPolicy>,
    /// 类型化 RPC 事件广播（带单调 sequence/revision）。
    pub rpc_events: broadcast::Sender<RpcEvent>,
    pub workspace_revision: AtomicU64,
    pub event_sequence: AtomicU64,
    pub pending_cli_paths: Mutex<Vec<String>>,
    pub generation: AtomicU64,
    pub computed_count: AtomicU64,
    /// 最近阶段耗时（有界历史），用于诊断接口。
    pub stage_timings: Mutex<Vec<StageTiming>>,
    /// 各类结果来源统计：memory_hit（内存结果复用）与 computed（原生重算）。
    pub cache_sources: Mutex<BTreeMap<String, CacheSourceStats>>,
    /// 非法日志转换后台操作（有界队列与取消/清理）。
    pub conversions: ConversionService,
}

impl AppState {
    pub fn new() -> Self {
        let (rpc_events, _rpc_rx) = broadcast::channel(1024);
        let mut cache_sources = BTreeMap::new();
        for key in ["pipeline", "search", "level_stats"] {
            cache_sources.insert(
                key.to_string(),
                CacheSourceStats {
                    memory_hit: 0,
                    computed: 0,
                },
            );
        }
        Self {
            sessions: Mutex::new(HashMap::new()),
            pending_opens: Mutex::new(HashMap::new()),
            workspace_dir: Mutex::new(None),
            workspaces: Mutex::new(WorkspaceCache::new(MAX_CACHED_WORKSPACES)),
            cache_size_mb: Mutex::new(DEFAULT_CACHE_MB),
            max_workers: Mutex::new(4),
            plan_cache: Mutex::new(PlanCache::new(DEFAULT_CACHE_MB * 1024 * 1024)),
            access_policy: Mutex::new(AccessPolicy::default()),
            rpc_events,
            workspace_revision: AtomicU64::new(0),
            event_sequence: AtomicU64::new(0),
            pending_cli_paths: Mutex::new(Vec::new()),
            generation: AtomicU64::new(0),
            computed_count: AtomicU64::new(0),
            stage_timings: Mutex::new(Vec::new()),
            cache_sources: Mutex::new(cache_sources),
            conversions: ConversionService::new(),
        }
    }

    /// 记录一次阶段耗时（最近 128 条，避免诊断历史无限增长）。
    pub fn record_stage_timing(&self, stage: &str, file_id: Option<&str>, elapsed: Duration) {
        let duration_ms = elapsed.as_millis().min(u64::MAX as u128) as u64;
        let mut timings = self.stage_timings.lock().unwrap();
        timings.push(StageTiming {
            stage: stage.to_string(),
            duration_ms,
            file_id: file_id.map(str::to_string),
        });
        let max_entries = 128;
        if timings.len() > max_entries {
            let excess = timings.len() - max_entries;
            timings.drain(0..excess);
        }
    }

    /// 记录一次查询结果来源（内存复用 vs 原生重算）。
    pub fn record_cache_source(&self, key: &str, memory_hit: bool) {
        let mut sources = self.cache_sources.lock().unwrap();
        let entry = sources.entry(key.to_string()).or_insert(CacheSourceStats {
            memory_hit: 0,
            computed: 0,
        });
        if memory_hit {
            entry.memory_hit += 1;
        } else {
            entry.computed += 1;
        }
    }

    pub fn stage_timings_snapshot(&self) -> Vec<StageTiming> {
        self.stage_timings.lock().unwrap().clone()
    }

    pub fn cache_sources_snapshot(&self) -> BTreeMap<String, CacheSourceStats> {
        self.cache_sources.lock().unwrap().clone()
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
        let mut session = arc.lock().unwrap();
        let stale = session.source_baseline_state() == SourceBaselineState::Stale;
        Some(session.to_file_snapshot_with_stale_source(file_id, stale))
    }

    /// GetFileInfo 入口的共享栅栏：陈旧源返回可静默丢弃的 `stale`，
    /// 不基于旧索引/新字节构造不一致的书签快照；安全追加仍可服务旧快照。
    pub fn file_snapshot_checked(&self, file_id: &str) -> Result<Option<FileSnapshot>, RpcError> {
        let Some(arc) = self.get_session(file_id) else {
            return Ok(None);
        };
        let mut session = arc.lock().unwrap();
        ensure_source_baseline_for_read(&mut session, file_id)?;
        Ok(Some(session.to_file_snapshot(file_id)))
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
        let dir = normalize_absolute_path(dir);
        let mut guard = self.workspace_dir.lock().unwrap();
        if guard.is_none() {
            *guard = Some(dir);
        }
    }

    /// 只读解析工作区根：按 folder_path 定位但不切换/不设置当前 workspace_dir。
    fn workspace_root_for_read(&self, folder_path: Option<&str>) -> Option<PathBuf> {
        if let Some(fp) = folder_path.filter(|s| !s.trim().is_empty()) {
            return Some(normalize_absolute_path(crate::expand_tilde(fp)));
        }
        self.current_workspace_dir()
    }

    pub fn workspace_root_for(&self, folder_path: Option<&str>) -> Option<PathBuf> {
        if let Some(fp) = folder_path.filter(|s| !s.trim().is_empty()) {
            let root = normalize_absolute_path(crate::expand_tilde(fp));
            let mut guard = self.workspace_dir.lock().unwrap();
            if guard.as_ref() != Some(&root) {
                *guard = Some(root.clone());
            }
            return Some(root);
        }
        self.current_workspace_dir()
    }

    fn empty_doc() -> WorkspaceDoc {
        WorkspaceDoc {
            version: WORKSPACE_DOC_VERSION,
            kv: BTreeMap::new(),
            files: Vec::new(),
        }
    }

    /// 解析并规范化工作区文档：
    /// - 返回 `None` 表示顶层结构/版本不可恢复；
    /// - 返回 `Some((doc, repaired))`，`repaired=true` 表示丢弃了坏条目或迁移了旧 schema。
    fn normalize_doc_value(value: &Value) -> Option<(WorkspaceDoc, bool)> {
        let obj = value.as_object()?;
        let mut repaired = false;
        let version = match obj.get("version") {
            None | Some(Value::Null) => {
                repaired = true;
                WORKSPACE_DOC_VERSION
            }
            Some(Value::Number(number)) => {
                let version = number.as_u64()?;
                if version > WORKSPACE_DOC_VERSION as u64 {
                    return None;
                }
                if version != WORKSPACE_DOC_VERSION as u64 {
                    repaired = true;
                }
                WORKSPACE_DOC_VERSION
            }
            Some(_) => return None,
        };

        let mut kv = BTreeMap::new();
        match obj.get("kv") {
            None | Some(Value::Null) => {}
            Some(Value::Object(map)) => {
                for (key, value) in map {
                    if let Value::String(text) = value {
                        kv.insert(key.clone(), text.clone());
                    } else {
                        repaired = true;
                    }
                }
            }
            Some(_) => repaired = true,
        }

        let mut files = Vec::new();
        match obj.get("files") {
            None | Some(Value::Null) => {}
            Some(Value::Array(items)) => {
                for item in items {
                    if !item.is_object() {
                        repaired = true;
                        continue;
                    }
                    match item.get("path") {
                        Some(Value::String(path)) if !path.trim().is_empty() => {
                            files.push(item.clone())
                        }
                        None => files.push(item.clone()),
                        _ => repaired = true,
                    }
                }
            }
            Some(_) => repaired = true,
        }

        Some((
            WorkspaceDoc {
                version,
                kv,
                files,
            },
            repaired,
        ))
    }

    fn parse_doc_text(text: &str) -> Result<(WorkspaceDoc, bool), String> {
        let value: Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
        Self::normalize_doc_value(&value).ok_or_else(|| "invalid workspace document".to_string())
    }

    fn write_atomic(root: &Path, file_name: &str, text: &str) -> bool {
        // 受管 `.loglayer` 目录逐级拒绝符号链接/普通文件并收紧为私有可写目录；
        // 文件写入使用唯一临时文件 + create_new，拒绝预置符号链接条目越界写。
        let Ok(dir) = loglayer_core::managed_dir::ensure_managed_dir(root, &[".loglayer"])
        else {
            return false;
        };
        loglayer_core::managed_dir::write_managed_file_atomic(&dir, file_name, text.as_bytes())
            .is_ok()
    }

    fn write_doc_file(root: &Path, doc: &WorkspaceDoc) -> bool {
        let Ok(text) = serde_json::to_string_pretty(doc) else {
            return false;
        };
        Self::write_atomic(root, "workspace.json", &text)
    }

    fn quarantine_raw(root: &Path, raw: &str) {
        let _ = Self::write_atomic(root, "workspace.corrupt.json", raw);
    }

    fn load_doc(root: &Path) -> WorkspaceDoc {
        // 读取前校验 `.loglayer` 是真实目录而非符号链接，避免经预置链接读取外部文档。
        let Ok(dir) =
            loglayer_core::managed_dir::validate_managed_dir(root, &[".loglayer"], false, false)
        else {
            return Self::empty_doc();
        };
        let raw = loglayer_core::managed_dir::read_managed_text(&dir, "workspace.json");
        if let Some(text) = raw.as_deref() {
            match Self::parse_doc_text(text) {
                Ok((doc, false)) => return doc,
                Ok((doc, true)) => {
                    // 部分损坏/旧 schema：隔离原始坏数据，写回清洗后的文档。
                    Self::quarantine_raw(root, text);
                    let _ = Self::write_doc_file(root, &doc);
                    return doc;
                }
                Err(_) => {
                    // 截断/非法 JSON：优先回退到上一次有效备份。
                    if let Some(backup_text) =
                        loglayer_core::managed_dir::read_managed_text(&dir, "workspace.bak.json")
                    {
                        if let Ok((doc, _)) = Self::parse_doc_text(&backup_text) {
                            Self::quarantine_raw(root, text);
                            let _ = Self::write_doc_file(root, &doc);
                            return doc;
                        }
                    }
                    // 无可用备份：隔离坏文件并回退空文档，不阻断启动（写回清洗后的空文档与既有恢复语义一致）。
                    Self::quarantine_raw(root, text);
                    let empty = Self::empty_doc();
                    let _ = Self::write_doc_file(root, &empty);
                    return empty;
                }
            }
        }
        // 主文档缺失（或为符号链接/不可读）：尝试恢复备份。
        if let Some(backup_text) =
            loglayer_core::managed_dir::read_managed_text(&dir, "workspace.bak.json")
        {
            if let Ok((doc, _)) = Self::parse_doc_text(&backup_text) {
                let _ = Self::write_doc_file(root, &doc);
                return doc;
            }
        }
        Self::empty_doc()
    }

    fn persist_doc(root: &Path, doc: &WorkspaceDoc) -> bool {
        // 仅将有效且无需修复的上一版文档轮换为备份，避免坏数据覆盖备份。
        if let Ok(dir) =
            loglayer_core::managed_dir::validate_managed_dir(root, &[".loglayer"], false, false)
        {
            if let Some(existing) =
                loglayer_core::managed_dir::read_managed_text(&dir, "workspace.json")
            {
                if let Ok((_, false)) = Self::parse_doc_text(&existing) {
                    let _ = Self::write_atomic(root, "workspace.bak.json", &existing);
                }
            }
        }
        Self::write_doc_file(root, doc)
    }

    pub fn with_workspace<F, R>(&self, folder_path: Option<&str>, f: F) -> Option<R>
    where
        F: FnOnce(&mut WorkspaceDoc, &Path) -> R,
    {
        let root = self.workspace_root_for(folder_path)?;
        let mut docs = self.workspaces.lock().unwrap();
        let doc = docs.get_or_load(&root, Self::load_doc);
        // 持久化失败时回滚内存文档，避免返回失败却让后续读取看到未落盘的脏状态。
        let previous = doc.clone();
        let result = f(doc, &root);
        if Self::persist_doc(&root, doc) {
            Some(result)
        } else {
            *doc = previous;
            None
        }
    }

    /// 只读访问某工作区根对应的文档（不修改当前 workspace_dir，也不触发写盘）。
    fn read_workspace_doc<F, R>(&self, root: &Path, f: F) -> R
    where
        F: FnOnce(&WorkspaceDoc) -> R,
    {
        let mut docs = self.workspaces.lock().unwrap();
        let doc = docs.get_or_load(root, Self::load_doc);
        f(doc)
    }

    pub fn get_workspace_state(&self, key: &str, folder_path: Option<&str>) -> String {
        let Some(root) = self.workspace_root_for_read(folder_path) else {
            return String::new();
        };
        self.read_workspace_doc(&root, |doc| doc.kv.get(key).cloned().unwrap_or_default())
    }

    pub fn put_workspace_state(&self, folder_path: Option<&str>, key: &str, value: &str) -> bool {
        self.with_workspace(folder_path, |doc, _| {
            doc.kv.insert(key.to_string(), value.to_string());
            true
        })
        .unwrap_or(false)
    }

    pub fn get_workspace_files(&self, folder_path: Option<&str>) -> Vec<Value> {
        let Some(root) = self.workspace_root_for_read(folder_path) else {
            return Vec::new();
        };
        self.read_workspace_doc(&root, |doc| doc.files.clone())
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
        let Some(root) = self.workspace_root_for_read(Some(folder_path)) else {
            return String::new();
        };
        self.read_workspace_doc(&root, |doc| {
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
    }

    pub fn bookmark_key(root: Option<&Path>, source_path: &Path) -> String {
        let stored = match root {
            Some(root) => to_stored_path(root, &source_path.to_string_lossy()),
            None => source_path.to_string_lossy().to_string(),
        };
        format!("bookmarks.{stored}")
    }

    pub fn load_bookmarks_for_root(
        &self,
        root: Option<&Path>,
        source_path: &Path,
    ) -> BTreeMap<u64, String> {
        let key = Self::bookmark_key(root, source_path);
        let Some(root) = root else {
            return BTreeMap::new();
        };
        let raw = self.read_workspace_doc(root, |doc| doc.kv.get(&key).cloned().unwrap_or_default());
        if raw.is_empty() {
            return BTreeMap::new();
        }
        let Ok(Value::Object(map)) = serde_json::from_str::<Value>(&raw) else {
            return BTreeMap::new();
        };
        let mut out = BTreeMap::new();
        for (k, v) in map {
            if let Ok(idx) = k.parse::<u64>() {
                // 旧 Python 恢复语义：非字符串注释归一为空字符串，而不是丢弃整条书签。
                let comment = v.as_str().unwrap_or("").to_string();
                out.insert(idx, comment);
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

    fn bookmark_anchor_key(root: Option<&Path>, source_path: &Path) -> String {
        format!("bookmarkAnchors.{}", {
            let stored = match root {
                Some(root) => to_stored_path(root, &source_path.to_string_lossy()),
                None => source_path.to_string_lossy().to_string(),
            };
            stored
        })
    }

    pub fn load_bookmark_anchors_for_root(
        &self,
        root: Option<&Path>,
        source_path: &Path,
    ) -> BTreeMap<u64, ContentAnchor> {
        let key = Self::bookmark_anchor_key(root, source_path);
        let Some(root) = root else {
            return BTreeMap::new();
        };
        let raw = self.read_workspace_doc(root, |doc| doc.kv.get(&key).cloned().unwrap_or_default());
        if raw.is_empty() {
            return BTreeMap::new();
        }
        let Ok(Value::Object(map)) = serde_json::from_str::<Value>(&raw) else {
            return BTreeMap::new();
        };
        let mut out = BTreeMap::new();
        for (line, value) in map {
            if let (Ok(line), Ok(anchor)) = (line.parse::<u64>(), serde_json::from_value::<ContentAnchor>(value)) {
                out.insert(line, anchor);
            }
        }
        out
    }

    pub fn save_bookmark_anchors(
        &self,
        source_path: &Path,
        anchors: &BTreeMap<u64, ContentAnchor>,
    ) {
        let root = self.current_workspace_dir();
        let key = Self::bookmark_anchor_key(root.as_deref(), source_path);
        let mut map = serde_json::Map::new();
        for (line, anchor) in anchors {
            if let Ok(value) = serde_json::to_value(anchor) {
                map.insert(line.to_string(), value);
            }
        }
        self.put_workspace_state(None, &key, &Value::Object(map).to_string());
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

    /// 目标路径是否与任一已打开会话的源文件同身份（含原路径、别名与 gzip 解压派生源）。
    /// 写入用户可控输出前必须先检查，避免截断仍被只读 mmap 映射的源文件触发 SIGBUS
    /// 或其他会话读取到陈旧/损坏内容。锁外逐个会话比较，不持有 sessions 锁做 I/O。
    pub fn any_open_source_matches(&self, target: &Path) -> bool {
        let sessions: Vec<Arc<Mutex<Session>>> = {
            let guard = self.sessions.lock().unwrap();
            guard.values().cloned().collect()
        };
        for arc in sessions {
            let Ok(session) = arc.lock() else {
                continue;
            };
            if crate::access::paths_refer_to_same_file(target, &session.source_path)
                || crate::access::paths_refer_to_same_file(target, &session.source.path)
            {
                return true;
            }
        }
        false
    }

}

fn to_stored_path(root: &Path, abs_path: &str) -> String {
    if abs_path.is_empty() {
        return String::new();
    }
    let path = Path::new(abs_path);
    if let Ok(rel) = path.strip_prefix(root) {
        if !rel.starts_with("..") {
            let stored = rel.to_string_lossy();
            #[cfg(windows)]
            {
                return stored.replace('\\', "/");
            }
            #[cfg(not(windows))]
            {
                return stored.into_owned();
            }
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

fn canonical_json(value: &Value) -> String {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let mut out = String::from("{");
            for (index, key) in keys.into_iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::to_string(key).unwrap_or_default());
                out.push(':');
                out.push_str(&canonical_json(&map[key]));
            }
            out.push('}');
            out
        }
        Value::Array(items) => {
            let mut out = String::from("[");
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                out.push_str(&canonical_json(item));
            }
            out.push(']');
            out
        }
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

/// 仅渲染显示、不影响计划可见性/匹配结果的图层类型。
fn layer_affects_plan(layer: &LayerSpec) -> bool {
    !matches!(
        layer.kind.as_str(),
        "HIGHLIGHT"
            | "ROWTINT"
            | "JSON_FIELD_HIGHLIGHT"
            | "JSON_STRUCTURED"
            | "BOOKMARK"
            | "FOLDER"
    )
}

/// 规范化图层功能键：仅包含影响计划结果的功能图层（类型/启用/配置，按原顺序），
/// 忽略纯渲染层以及 id/name/折叠/锁定/分组等 UI 元数据，并对配置对象键排序。
pub fn canonical_layers_key(layers: &[LayerSpec]) -> String {
    let mut out = String::from("[");
    let mut first = true;
    for layer in layers.iter().filter(|layer| layer_affects_plan(layer)) {
        if !first {
            out.push(',');
        }
        first = false;
        let entry = json!({
            "type": layer.kind,
            "enabled": layer.enabled,
            "config": layer.config,
        });
        out.push_str(&canonical_json(&entry));
    }
    out.push(']');
    out
}

/// 缓存键：源版本（generation/编码/大小/行数）+ 规范化计划配置 + 引擎版本。
pub fn plan_cache_key(source: &SourceFile, layers: &[LayerSpec], search_key: &str) -> String {
    let layers_hash = fnv1a_hex(canonical_layers_key(layers).as_bytes());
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

pub fn parse_render_layers_from_json(layers_json: &str) -> Vec<RenderLayer> {
    serde_json::from_str::<Value>(layers_json)
        .ok()
        .and_then(|value| loglayer_core::render::parse_render_layers(&value).ok())
        .unwrap_or_default()
}

pub fn layers_allow_cache(layers: &[LayerSpec]) -> bool {
    // 仅 anchor=latest 的相对时间过滤在同一源版本内是确定性的，可复用计划缓存；
    // anchor=now（缺省）cutoff 随时间变化，不进入计划缓存。
    !layers.iter().any(|layer| {
        layer.enabled
            && layer.kind == "RELATIVE_TIME_FILTER"
            && layer.config.get("anchor").and_then(|v| v.as_str()) != Some("latest")
    })
}

pub(crate) const RENDER_LINE_MAX_BYTES: usize = loglayer_core::render::VIEW_LINE_MAX_BYTES;
pub(crate) const PREVIEW_LINE_MAX_BYTES: usize = 200;

/// 统一行读取展示语义：移除 CR（行内 LF 替换为空格），按字节上限截断（仅渲染/导出追截断标记），再应用 Transform。
#[allow(dead_code)]
pub(crate) fn format_view_line(
    raw: &str,
    layers: &[LayerSpec],
    max_bytes: usize,
    mark_truncated: bool,
) -> String {
    let plan = TransformPlan::compile(layers);
    format_view_line_with_plan(raw, &plan, max_bytes, mark_truncated)
}

pub(crate) fn format_view_line_with_plan(
    raw: &str,
    plan: &TransformPlan,
    max_bytes: usize,
    mark_truncated: bool,
) -> String {
    let content =
        loglayer_core::render::clean_and_truncate_line(raw, max_bytes, mark_truncated);
    if plan.is_empty() {
        content
    } else {
        plan.apply(&content)
    }
}

#[allow(dead_code)]
pub(crate) fn view_line_text(
    source: &SourceFile,
    layers: &[LayerSpec],
    physical: u64,
    max_bytes: usize,
    mark_truncated: bool,
) -> Option<String> {
    let plan = TransformPlan::compile(layers);
    view_line_text_with_plan(source, &plan, physical, max_bytes, mark_truncated)
}

pub(crate) fn view_line_text_with_plan(
    source: &SourceFile,
    plan: &TransformPlan,
    physical: u64,
    max_bytes: usize,
    mark_truncated: bool,
) -> Option<String> {
    let raw = source.read_physical(physical)?;
    Some(format_view_line_with_plan(&raw, plan, max_bytes, mark_truncated))
}

impl Session {
    pub fn open(
        state: &AppState,
        file_id: &str,
        file_path: &str,
        requested_encoding: Option<&str>,
    ) -> Result<Session, loglayer_core::CoreError> {
        Self::open_with_progress(state, file_id, file_path, requested_encoding, None)
    }

    pub fn open_with_progress(
        state: &AppState,
        _file_id: &str,
        file_path: &str,
        requested_encoding: Option<&str>,
        progress: Option<&dyn Fn(u32)>,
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
        let target_workspace = normalize_absolute_path(
            state
                .current_workspace_dir()
                .unwrap_or_else(|| source_path.parent().unwrap_or(Path::new(".")).to_path_buf()),
        );
        let target_loglayer_existed = target_workspace.join(".loglayer").exists();
        let read_path = if compressed {
            materialize_gzip(&source_path, Some(&target_workspace))?
        } else {
            resolved.clone()
        };
        // 合法 gzip 解压后校验/编码/索引失败时同样清理受管解压缓存与新建的空 .loglayer 目录，避免残留派生文件。
        let cleanup_read_path = |path: &Path| {
            if compressed {
                let _ = fs::remove_file(path);
                if let Some(parent) = path.parent() {
                    let _ = fs::remove_dir(parent);
                    if !target_loglayer_existed {
                        if let Some(root) = parent.parent().filter(|dir| {
                            dir.file_name().and_then(|name| name.to_str()) == Some(".loglayer")
                        }) {
                            let _ = fs::remove_dir(root);
                        }
                    }
                }
            }
        };
        // generation 仅在成功打开后递增（失败不消耗版本号），入口内先用临时值占位。
        let provisional_generation = state.generation.load(Ordering::SeqCst).saturating_add(1);
        let opened = match SourceFile::open_validated(
            &read_path,
            &source_path,
            compressed,
            requested_encoding,
            provisional_generation,
            progress,
            None,
        ) {
            Ok(opened) => opened,
            Err(error) => {
                cleanup_read_path(&read_path);
                return Err(error);
            }
        };
        let generation = state.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let mut source = opened.source;
        source.generation = generation;
        if let Some(callback) = progress {
            callback(100);
        }
        let converted_from = text_validation::converted_metadata_for(&source_path);
        let json_info = detect_json_lines(source.json_sample_lines(200));
        let bookmark_root = state
            .current_workspace_dir()
            .unwrap_or_else(|| target_workspace.clone());
        let bookmarks = state.load_bookmarks_for_root(Some(&bookmark_root), &source_path);
        let mut bookmark_anchors =
            state.load_bookmark_anchors_for_root(Some(&bookmark_root), &source_path);
        bookmark_anchors.retain(|line, _| bookmarks.contains_key(line));
        let (last_size, mtime_ns, ctime_ns, file_dev, file_ino) =
            match crate::watch::read_meta(&source_path) {
                Ok(meta) => (
                    meta.size,
                    meta.mtime_ns,
                    meta.ctime_ns,
                    meta.dev,
                    meta.ino,
                ),
                Err(_) => (0, 0, 0, 0, 0),
            };
        let line_count = source.line_count();
        let initial_result = Arc::new(PlanResult::all_visible(line_count));
        let effective_matches = initial_result.matches.clone();
        let display = DisplayState::new(&initial_result);
        let render_plan = Arc::new(RenderPlan::compile(&[], json_info.is_json_lines));
        let transform_plan = Arc::new(TransformPlan::compile(&[]));
        let mut session = Session {
            instance_id: uuid_like(generation),
            source: Arc::new(source),
            source_path,
            compressed,
            converted_from,
            json_info,
            layers: Vec::new(),
            layers_json: "[]".into(),
            render_layers: Vec::new(),
            render_plan,
            transform_plan,
            search_config: None,
            effective_matches: effective_matches.clone(),
            result: initial_result,
            display,
            level_stats_cache: None,
            level_stats_lock: Arc::new(tokio::sync::Mutex::new(())),
            time_summaries: empty_time_summary_cache(),
            bookmarks,
            bookmark_anchors,
            revision: 0,
            sequence: 0,
            generation,
            watch_generation: 0,
            appended_total: 0,
            watch_state: if compressed {
                WatchState::Unavailable
            } else {
                WatchState::Ready
            },
            watch_change: "unchanged".into(),
            last_size,
            last_mtime_ns: mtime_ns,
            last_ctime_ns: ctime_ns,
            file_dev,
            file_ino,
            job_seq: 0,
            stats_seq: 0,
            stats_cancel: None,
            stats_cache: None,
            active_cancel: None,
            watch_job_seq: 0,
            watch_cancel: None,
            verified_append_meta: None,
        };
        // 旧文档没有锚点时，基于当前源版本为已有书签补齐锚点数据。
        let missing_lines: Vec<u64> = session
            .bookmarks
            .keys()
            .copied()
            .filter(|line| !session.bookmark_anchors.contains_key(line))
            .collect();
        for line in missing_lines {
            if let Some(anchor) = session.anchor_for_line(line) {
                session.bookmark_anchors.insert(line, anchor);
            }
        }
        Ok(session)
    }
}

fn encode_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn decode_hex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 {
        return None;
    }
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        let high = (pair[0] as char).to_digit(16)?;
        let low = (pair[1] as char).to_digit(16)?;
        out.push(((high << 4) | low) as u8);
    }
    Some(out)
}

fn raw_hex_if_non_utf8(bytes: &[u8]) -> Option<String> {
    std::str::from_utf8(bytes)
        .is_err()
        .then(|| encode_hex(bytes))
}

fn raw_bytes_from_protocol(hex: &Option<String>, fallback: &str) -> Vec<u8> {
    hex.as_deref()
        .and_then(decode_hex)
        .unwrap_or_else(|| fallback.as_bytes().to_vec())
}

fn anchor_protocol_from_record(
    source_id: &SourceId,
    source_version: &SourceVersion,
    record: &AnchorRecord,
    dangling: bool,
) -> ContentAnchor {
    ContentAnchor {
        source_id: source_id.clone(),
        source_version: source_version.clone(),
        byte_start: record.byte_start,
        byte_end: record.byte_end,
        quote_hash: record.quote_hash.clone(),
        quote: record.quote.clone(),
        context_before: record.context_before.clone(),
        context_after: record.context_after.clone(),
        quote_raw_hex: raw_hex_if_non_utf8(&record.quote_raw),
        context_before_raw_hex: raw_hex_if_non_utf8(&record.context_before_raw),
        context_after_raw_hex: raw_hex_if_non_utf8(&record.context_after_raw),
        dangling,
    }
}

fn anchor_record_from_protocol(anchor: &ContentAnchor) -> AnchorRecord {
    AnchorRecord {
        byte_start: anchor.byte_start,
        byte_end: anchor.byte_end,
        quote_hash: anchor.quote_hash.clone(),
        quote: anchor.quote.clone(),
        context_before: anchor.context_before.clone(),
        context_after: anchor.context_after.clone(),
        quote_raw: raw_bytes_from_protocol(&anchor.quote_raw_hex, &anchor.quote),
        context_before_raw: raw_bytes_from_protocol(
            &anchor.context_before_raw_hex,
            &anchor.context_before,
        ),
        context_after_raw: raw_bytes_from_protocol(
            &anchor.context_after_raw_hex,
            &anchor.context_after,
        ),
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

#[cfg(test)]
mod persistence_tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    fn workspace_root(dir: &tempfile::TempDir) -> String {
        dir.path().to_string_lossy().to_string()
    }

    fn doc_dir(dir: &tempfile::TempDir) -> PathBuf {
        dir.path().join(".loglayer")
    }

    #[test]
    fn source_versions_track_identity_size_fingerprint_and_encoding() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.log");
        fs::write(&path, "alpha\nbeta\n").unwrap();
        let state = AppState::new();
        let first = Session::open(&state, "f", path.to_str().unwrap(), None).unwrap();
        let first_id = first.source_id();
        let first_version = first.source_version();
        assert_eq!(first_version.encoding, "utf-8");
        assert_eq!(first_version.cutoff_bytes, None);
        // Windows 上映射中的文件不能截断改写，先释放旧会话的 mmap 再改写。
        drop(first);

        // 同路径同大小改写：source_id 保持，内容指纹变化产生新版本
        fs::write(&path, "gamma\ndell\n").unwrap();
        let rewritten = Session::open(&state, "f", path.to_str().unwrap(), None).unwrap();
        let rewritten_version = rewritten.source_version();
        assert_eq!(rewritten.source_id(), first_id);
        assert_eq!(rewritten_version.size, first_version.size);
        assert_ne!(rewritten_version.fingerprint, first_version.fingerprint);
        assert_ne!(rewritten_version, first_version);
        // Windows 上映射中的文件不能截断改写，先释放旧会话的 mmap 再追加。
        drop(rewritten);

        // 追加：大小变化产生新版本
        fs::write(&path, "gamma\ndelta\nextra\n").unwrap();
        let appended = Session::open(&state, "f", path.to_str().unwrap(), None).unwrap();
        assert!(appended.source_version().size > rewritten_version.size);
        assert_ne!(appended.source_version().fingerprint, rewritten_version.fingerprint);

        // 编码切换与 cutoff 视图进入 SourceVersion
        let gbk = Session::open(&state, "f", path.to_str().unwrap(), Some("gbk")).unwrap();
        assert_eq!(gbk.source_version().encoding, "gbk");
        let cutoff = gbk.source.cutoff_view(5, gbk.source.generation);
        let version = SourceVersion {
            source_id: gbk.source_id(),
            generation: cutoff.generation,
            size: cutoff.size,
            fingerprint: format!("{}-cutoff", gbk.source_version().fingerprint),
            encoding: cutoff.encoding.clone(),
            cutoff_bytes: cutoff.cutoff_bytes,
        };
        assert_eq!(version.cutoff_bytes, Some(5));
        assert_eq!(cutoff.line_count(), 1);

        // 不同路径/空文件：来源身份不同，空文件版本可用
        let other_path = dir.path().join("empty.log");
        fs::write(&other_path, "").unwrap();
        let empty = Session::open(&state, "e", other_path.to_str().unwrap(), None).unwrap();
        assert_ne!(empty.source_id(), first_id);
        assert_eq!(empty.source_version().size, 0);
        assert_eq!(empty.source.line_count(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn workspace_persistence_rejects_symlinked_loglayer_dir() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), dir.path().join(".loglayer")).unwrap();
        let state = AppState::new();
        let root = dir.path().to_string_lossy().to_string();
        assert!(!state.put_workspace_state(Some(&root), "k", "v"));
        assert_eq!(
            fs::read_dir(outside.path()).unwrap().count(),
            0,
            "符号链接 .loglayer 目标不得被写入 workspace 文档"
        );
        fs::write(
            outside.path().join("workspace.json"),
            r#"{"version":2,"kv":{"k":"leak"},"files":[]}"#,
        )
        .unwrap();
        assert_eq!(
            state.get_workspace_state("k", Some(&root)),
            "",
            "不得经符号链接 .loglayer 读取工作区外部文档"
        );
    }

    #[cfg(unix)]
    #[test]
    fn workspace_persistence_rejects_preplanted_symlink_entries() {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let log_dir = doc_dir(&dir);
        fs::create_dir_all(&log_dir).unwrap();
        let root = dir.path().to_string_lossy().to_string();

        // 预置旧临时文件名为符号链接：原子写不得跟随覆盖外部文件。
        let victim_tmp = outside.path().join("victim-tmp.txt");
        fs::write(&victim_tmp, "keep-tmp").unwrap();
        symlink(&victim_tmp, log_dir.join("workspace.tmp")).unwrap();
        let state = AppState::new();
        assert!(state.put_workspace_state(Some(&root), "k", "v"));
        assert_eq!(
            fs::read_to_string(&victim_tmp).unwrap(),
            "keep-tmp",
            "原子写不得经预置符号链接临时文件覆盖外部文件"
        );
        assert_eq!(state.get_workspace_state("k", Some(&root)), "v");

        // 主文档为符号链接：读取不得跟随外部文件，写入不得把外部内容轮换为备份。
        let outside_doc = outside.path().join("outside-workspace.json");
        let external_content =
            r#"{"version":2,"kv":{"leak":"secret","k":"stale"},"files":[{"path":"x.log"}]}"#;
        fs::write(&outside_doc, external_content).unwrap();
        fs::remove_file(log_dir.join("workspace.json")).unwrap();
        symlink(&outside_doc, log_dir.join("workspace.json")).unwrap();
        let reader = AppState::new();
        assert_eq!(
            reader.get_workspace_state("leak", Some(&root)),
            "",
            "不得经符号链接 workspace.json 读取外部文档"
        );
        assert!(
            reader.get_workspace_files(Some(&root)).is_empty(),
            "不得读取符号链接外部文档中的文件历史"
        );
        assert!(reader.put_workspace_state(Some(&root), "k2", "v2"));
        assert_eq!(
            fs::read_to_string(&outside_doc).unwrap(),
            external_content,
            "写入不得改写符号链接指向的外部文档"
        );
        let backup = log_dir.join("workspace.bak.json");
        if backup.exists() {
            assert!(
                !fs::read_to_string(&backup).unwrap().contains("leak"),
                "外部文档不得被轮换写入备份"
            );
        }

        // 备份为符号链接且主文档损坏：恢复不得跟随备份链接泄漏外部文档。
        fs::write(log_dir.join("workspace.json"), "{truncated").unwrap();
        let victim_backup = outside.path().join("victim-backup.json");
        let backup_content =
            r#"{"version":2,"kv":{"bakLeak":"secret"},"files":[]}"#;
        fs::write(&victim_backup, backup_content).unwrap();
        let _ = fs::remove_file(&backup);
        symlink(&victim_backup, &backup).unwrap();
        let corrupt_tmp = outside.path().join("victim-corrupt.txt");
        fs::write(&corrupt_tmp, "keep-corrupt").unwrap();
        symlink(&corrupt_tmp, log_dir.join("workspace.corrupt.tmp")).unwrap();
        let recovery = AppState::new();
        assert_eq!(
            recovery.get_workspace_state("bakLeak", Some(&root)),
            "",
            "不得经符号链接备份恢复并读取外部文档"
        );
        assert_eq!(
            fs::read_to_string(&victim_backup).unwrap(),
            backup_content,
            "损坏恢复不得改写符号链接备份目标"
        );
        assert_eq!(
            fs::read_to_string(&corrupt_tmp).unwrap(),
            "keep-corrupt",
            "隔离损坏文档的原子写不得跟随预置符号链接临时文件"
        );
    }

    #[test]
    fn stored_paths_preserve_platform_separator_semantics() {
        let root = Path::new("/ws");
        #[cfg(unix)]
        {
            assert_eq!(
                to_stored_path(root, "/ws/logs/a\\b.log"),
                "logs/a\\b.log",
                "Unix 反斜杠属于文件名字符，不得转成路径分隔符"
            );
            assert_ne!(
                AppState::bookmark_key(Some(root), Path::new("/ws/a\\b.log")),
                AppState::bookmark_key(Some(root), Path::new("/ws/a/b.log")),
                "Unix 不同文件的书签键不得冲突"
            );
        }
        #[cfg(windows)]
        {
            let root = Path::new("C:\\ws");
            assert_eq!(
                to_stored_path(root, "C:\\ws\\logs\\a.log"),
                "logs/a.log",
                "Windows 存储路径统一使用正斜杠"
            );
        }
    }

    #[test]
    fn workspace_root_normalizes_dot_segments_for_single_cache_and_document() {
        let dir = tempfile::tempdir().unwrap();
        let root = workspace_root(&dir);
        let nested = PathBuf::from(&root).join("sub");
        fs::create_dir_all(&nested).unwrap();
        let alias = nested.join("..");
        let alias_text = alias.to_string_lossy().to_string();
        let state = AppState::new();
        assert!(state.put_workspace_state(Some(&root), "a", "1"));
        assert!(state.put_workspace_state(Some(&alias_text), "b", "2"));
        assert_eq!(
            state.get_workspace_state("b", Some(&root)),
            "2",
            "等价路径必须共享同一工作区文档缓存"
        );
        assert_eq!(state.get_workspace_state("a", Some(&alias_text)), "1");
        assert_eq!(
            state.workspace_root_for(Some(&alias_text)),
            Some(PathBuf::from(&root))
        );
        assert!(state.put_workspace_state(Some(&root), "c", "3"));
        let restarted = AppState::new();
        assert_eq!(restarted.get_workspace_state("b", Some(&root)), "2");
        assert_eq!(restarted.get_workspace_state("c", Some(&root)), "3");
    }

    #[test]
    fn workspace_doc_cache_is_lru_bounded_and_reloads_evicted_roots() {
        let dirs: Vec<tempfile::TempDir> = (0..MAX_CACHED_WORKSPACES + 5)
            .map(|_| tempfile::tempdir().unwrap())
            .collect();
        let roots: Vec<String> = dirs.iter().map(workspace_root).collect();
        let state = AppState::new();
        // 写入超过上限的不同工作区根：缓存必须在每次写入后仍保持有界。
        for (i, root) in roots[..MAX_CACHED_WORKSPACES + 4].iter().enumerate() {
            assert!(
                state.put_workspace_state(Some(root), "k", &format!("v{i}")),
                "write root {i}"
            );
            assert!(
                state.workspaces.lock().unwrap().len() <= MAX_CACHED_WORKSPACES,
                "cache must stay bounded after writing root {i}"
            );
        }
        assert_eq!(
            state.workspaces.lock().unwrap().len(),
            MAX_CACHED_WORKSPACES
        );
        {
            let cache = state.workspaces.lock().unwrap();
            assert!(!cache.contains_key(Path::new(&roots[0])));
            assert!(!cache.contains_key(Path::new(&roots[3])));
            assert!(cache.contains_key(Path::new(
                &roots[MAX_CACHED_WORKSPACES + 3]
            )));
        }

        // 读取刷新 LRU：访问最旧缓存根后再写入新根，应淘汰未访问的次旧根而不是刚访问者。
        assert_eq!(state.get_workspace_state("k", Some(&roots[4])), "v4");
        assert!(state.put_workspace_state(
            Some(&roots[MAX_CACHED_WORKSPACES + 4]),
            "k",
            "v-new"
        ));
        assert_eq!(
            state.workspaces.lock().unwrap().len(),
            MAX_CACHED_WORKSPACES
        );
        {
            let cache = state.workspaces.lock().unwrap();
            assert!(cache.contains_key(Path::new(&roots[4])));
            assert!(cache.contains_key(Path::new(
                &roots[MAX_CACHED_WORKSPACES + 4]
            )));
            assert!(
                !cache.contains_key(Path::new(&roots[5])),
                "unused older root should be evicted"
            );
        }

        // 被淘汰根的后续写入必须先重新加载磁盘旧文档再合并，不能从空文档覆盖导致旧键丢失。
        assert!(state.put_workspace_state(Some(&roots[0]), "k2", "updated"));
        assert_eq!(
            state.workspaces.lock().unwrap().len(),
            MAX_CACHED_WORKSPACES
        );
        assert!(state.workspaces.lock().unwrap().contains_key(Path::new(&roots[0])));
        assert_eq!(state.get_workspace_state("k", Some(&roots[0])), "v0");
        assert_eq!(state.get_workspace_state("k2", Some(&roots[0])), "updated");
        // 重启后从磁盘恢复，淘汰与重新加载不丢失持久化状态。
        let restarted = AppState::new();
        assert_eq!(restarted.get_workspace_state("k", Some(&roots[0])), "v0");
        assert_eq!(restarted.get_workspace_state("k2", Some(&roots[0])), "updated");
        assert_eq!(restarted.get_workspace_state("k", Some(&roots[4])), "v4");
    }

    #[test]
    fn workspace_doc_cache_bounds_read_only_roots() {
        let dirs: Vec<tempfile::TempDir> = (0..MAX_CACHED_WORKSPACES + 3)
            .map(|_| tempfile::tempdir().unwrap())
            .collect();
        let state = AppState::new();
        for dir in &dirs {
            let root = workspace_root(dir);
            assert_eq!(state.get_workspace_state("missing", Some(&root)), "");
            assert!(
                state.workspaces.lock().unwrap().len() <= MAX_CACHED_WORKSPACES,
                "read-only loads must stay bounded"
            );
        }
    }

    #[test]
    fn workspace_doc_roundtrip_survives_restart_and_keeps_backup() {
        let dir = tempfile::tempdir().unwrap();
        let root = workspace_root(&dir);
        let state = AppState::new();
        assert!(state.put_workspace_state(Some(&root), "k1", "v1"));
        assert!(state.put_workspace_state(Some(&root), "k2", "v2"));
        let config = json!({
            "version": 2,
            "lastModified": "",
            "files": [{
                "path": "logs/app.log",
                "name": "app.log",
                "size": 12,
                "layers": [],
                "wasOpen": true,
            }],
            "activeFilePath": "logs/app.log",
        });
        assert!(state.save_workspace_config(&root, &config.to_string()));

        let restarted = AppState::new();
        assert_eq!(restarted.get_workspace_state("k1", Some(&root)), "v1");
        assert_eq!(restarted.get_workspace_state("k2", Some(&root)), "v2");
        let loaded: Value =
            serde_json::from_str(&restarted.load_workspace_config(&root)).unwrap();
        assert_eq!(loaded["activeFilePath"], "logs/app.log");
        assert_eq!(loaded["files"][0]["path"], "logs/app.log");
        assert_eq!(loaded["files"][0]["name"], "app.log");

        let dir_path = doc_dir(&dir);
        assert!(!dir_path.join("workspace.json.tmp").exists());
        let raw = fs::read_to_string(dir_path.join("workspace.json")).unwrap();
        let parsed: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed["version"], WORKSPACE_DOC_VERSION);
        assert!(dir_path.join("workspace.bak.json").exists());
    }

    #[test]
    fn truncated_json_falls_back_to_backup_and_quarantines_corrupt_raw() {
        let dir = tempfile::tempdir().unwrap();
        let root = workspace_root(&dir);
        let state = AppState::new();
        assert!(state.put_workspace_state(Some(&root), "k", "v1"));
        assert!(state.put_workspace_state(Some(&root), "k", "v2"));
        let main = doc_dir(&dir).join("workspace.json");
        fs::write(&main, "{\"version\":2,\"kv\":{\"k\":\"partial\"").unwrap();

        let restarted = AppState::new();
        assert_eq!(restarted.get_workspace_state("k", Some(&root)), "v1");
        let corrupt = fs::read_to_string(doc_dir(&dir).join("workspace.corrupt.json")).unwrap();
        assert!(corrupt.contains("partial"));
        let restored: Value =
            serde_json::from_str(&fs::read_to_string(&main).unwrap()).unwrap();
        assert_eq!(restored["kv"]["k"], "v1");
    }

    #[test]
    fn partial_corruption_isolates_bad_entries_and_repairs_document() {
        let dir = tempfile::tempdir().unwrap();
        let root = workspace_root(&dir);
        let log_dir = doc_dir(&dir);
        fs::create_dir_all(&log_dir).unwrap();
        let raw = json!({
            "version": 2,
            "kv": {
                "good": "yes",
                "badNumber": 7,
                "badNull": null,
                "nested": {"a": 1}
            },
            "files": [
                {"path": "a.log", "name": "a.log"},
                null,
                "oops",
                {"path": 7},
                {"path": ""},
                {"path": "b.log", "name": "b.log"}
            ]
        });
        fs::write(log_dir.join("workspace.json"), raw.to_string()).unwrap();

        let state = AppState::new();
        assert_eq!(state.get_workspace_state("good", Some(&root)), "yes");
        assert_eq!(state.get_workspace_state("badNumber", Some(&root)), "");
        let files = state.get_workspace_files(Some(&root));
        assert_eq!(files.len(), 2);
        assert_eq!(files[0]["path"], "a.log");
        assert_eq!(files[1]["path"], "b.log");

        let corrupt = fs::read_to_string(log_dir.join("workspace.corrupt.json")).unwrap();
        assert!(corrupt.contains("badNumber"));
        let repaired: Value =
            serde_json::from_str(&fs::read_to_string(log_dir.join("workspace.json")).unwrap())
                .unwrap();
        assert_eq!(repaired["version"], WORKSPACE_DOC_VERSION);
        assert_eq!(repaired["kv"]["good"], "yes");
        assert!(repaired["kv"].get("badNumber").is_none());
        assert_eq!(repaired["files"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn future_schema_version_is_quarantined_and_falls_back_to_safe_default() {
        let dir = tempfile::tempdir().unwrap();
        let root = workspace_root(&dir);
        let log_dir = doc_dir(&dir);
        fs::create_dir_all(&log_dir).unwrap();
        fs::write(
            log_dir.join("workspace.json"),
            json!({"version": 99, "kv": {"k": "future"}, "files": []}).to_string(),
        )
        .unwrap();

        let state = AppState::new();
        assert_eq!(state.get_workspace_state("k", Some(&root)), "");
        let corrupt = fs::read_to_string(log_dir.join("workspace.corrupt.json")).unwrap();
        assert!(corrupt.contains("\"version\":99"));
        let sanitized: Value =
            serde_json::from_str(&fs::read_to_string(log_dir.join("workspace.json")).unwrap())
                .unwrap();
        assert_eq!(sanitized["version"], WORKSPACE_DOC_VERSION);
    }

    #[test]
    fn old_schema_version_is_migrated_without_dropping_entries() {
        let dir = tempfile::tempdir().unwrap();
        let root = workspace_root(&dir);
        let log_dir = doc_dir(&dir);
        fs::create_dir_all(&log_dir).unwrap();
        fs::write(
            log_dir.join("workspace.json"),
            json!({
                "version": 1,
                "kv": {"k": "v"},
                "files": [{"path": "a.log", "name": "a.log"}]
            })
            .to_string(),
        )
        .unwrap();

        let state = AppState::new();
        assert_eq!(state.get_workspace_state("k", Some(&root)), "v");
        assert_eq!(state.get_workspace_files(Some(&root)).len(), 1);
        let migrated: Value =
            serde_json::from_str(&fs::read_to_string(log_dir.join("workspace.json")).unwrap())
                .unwrap();
        assert_eq!(migrated["version"], WORKSPACE_DOC_VERSION);
        assert!(log_dir.join("workspace.corrupt.json").exists());
    }

    #[test]
    fn concurrent_saves_remain_serialized_and_document_stays_parseable() {
        let dir = tempfile::tempdir().unwrap();
        let root = workspace_root(&dir);
        let state = Arc::new(AppState::new());
        let mut handles = Vec::new();
        for i in 0..8 {
            let state = state.clone();
            let root = root.clone();
            handles.push(thread::spawn(move || {
                for j in 0..15 {
                    assert!(state.put_workspace_state(
                        Some(&root),
                        &format!("k{i}"),
                        &format!("v{j}"),
                    ));
                }
            }));
        }
        for handle in handles {
            handle.join().unwrap();
        }

        let raw = fs::read_to_string(doc_dir(&dir).join("workspace.json")).unwrap();
        let parsed: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed["kv"].as_object().unwrap().len(), 8);
        let restarted = AppState::new();
        for i in 0..8 {
            assert_eq!(
                restarted.get_workspace_state(&format!("k{i}"), Some(&root)),
                "v14"
            );
        }
        assert!(!doc_dir(&dir).join("workspace.json.tmp").exists());
    }

    #[test]
    fn failed_workspace_persistence_rolls_back_in_memory_document() {
        let dir = tempfile::tempdir().unwrap();
        let root = workspace_root(&dir);
        // `.loglayer` 被普通文件占用，任何持久化写入都会失败。
        fs::write(dir.path().join(".loglayer"), "occupied").unwrap();
        let state = AppState::new();
        assert!(!state.put_workspace_state(Some(&root), "layout", "L"));
        assert_eq!(
            state.get_workspace_state("layout", Some(&root)),
            "",
            "写入失败不得在内存文档留下未持久化状态"
        );
        let files = vec![json!({"path": "a.log", "name": "a.log"})];
        assert!(!state.put_workspace_files(Some(&root), files));
        assert!(
            state.get_workspace_files(Some(&root)).is_empty(),
            "文件历史写入失败必须回滚内存列表"
        );
        let config = json!({
            "files": [{"path": "a.log", "name": "a.log"}],
            "activeFilePath": "a.log"
        });
        assert!(!state.save_workspace_config(&root, &config.to_string()));
        assert_eq!(state.load_workspace_config(&root), "");
        assert_eq!(state.get_workspace_state("activeFilePath", Some(&root)), "");
    }

    #[test]
    fn workspace_read_apis_do_not_create_or_rewrite_persistence() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_string_lossy().to_string();
        let state = AppState::new();
        assert_eq!(state.get_workspace_state("missing", Some(&root)), "");
        assert!(
            !dir.path().join(".loglayer").exists(),
            "只读状态查询不得创建 .loglayer/workspace.json"
        );
        assert!(
            state.current_workspace_dir().is_none(),
            "按 folder_path 读取不得切换当前工作区上下文"
        );

        let writer = AppState::new();
        assert!(writer.put_workspace_state(Some(&root), "k", "v"));
        let doc_path = dir.path().join(".loglayer").join("workspace.json");
        let backup_path = dir.path().join(".loglayer").join("workspace.bak.json");
        let before = fs::read(&doc_path).unwrap();
        assert!(!backup_path.exists());
        assert_eq!(writer.get_workspace_state("k", Some(&root)), "v");
        let _ = writer.get_workspace_files(Some(&root));
        let _ = writer.load_workspace_config(&root);
        assert_eq!(fs::read(&doc_path).unwrap(), before, "读接口不得重写 workspace.json");
        assert!(!backup_path.exists(), "读接口不得轮换/写入备份文件");
    }
}

#[cfg(test)]
mod plan_cache_policy_tests {
    use super::*;

    fn layers_from(config: serde_json::Value) -> Vec<loglayer_core::layers::LayerSpec> {
        loglayer_core::layers::parse_layers(&serde_json::json!([
            {
                "id": "l",
                "type": "RELATIVE_TIME_FILTER",
                "name": "relative",
                "enabled": true,
                "config": config,
            }
        ]))
        .unwrap()
    }

    #[test]
    fn canonical_layers_key_ignores_ui_metadata_and_config_key_order() {
        let layers = |value: serde_json::Value| {
            loglayer_core::layers::parse_layers(&value).unwrap()
        };
        let a = layers(serde_json::json!([{
            "id": "a",
            "type": "FILTER",
            "name": "原名",
            "enabled": true,
            "isCollapsed": false,
            "config": {"query": "ERROR", "regex": false, "extra": {"b": 2, "a": 1}}
        }]));
        let b = layers(serde_json::json!([{
            "id": "renamed-id",
            "type": "FILTER",
            "name": "新名字",
            "enabled": true,
            "isCollapsed": true,
            "config": {"extra": {"a": 1, "b": 2}, "regex": false, "query": "ERROR"}
        }]));
        assert_eq!(canonical_layers_key(&a), canonical_layers_key(&b));

        let disabled = layers(serde_json::json!([{
            "id": "a",
            "type": "FILTER",
            "name": "原名",
            "enabled": false,
            "config": {"query": "ERROR", "regex": false, "extra": {"a": 1, "b": 2}}
        }]));
        assert_ne!(canonical_layers_key(&a), canonical_layers_key(&disabled));
        let changed = layers(serde_json::json!([{
            "id": "a",
            "type": "FILTER",
            "name": "原名",
            "enabled": true,
            "config": {"query": "WARN", "regex": false, "extra": {"a": 1, "b": 2}}
        }]));
        assert_ne!(canonical_layers_key(&a), canonical_layers_key(&changed));

        // 仅渲染层（HIGHLIGHT/ROWTINT 等）配置变化不影响计划，不进入计划缓存键
        let with_render = layers(serde_json::json!([
            {"id": "a", "type": "FILTER", "name": "f", "enabled": true, "config": {"query": "ERROR"}},
            {"id": "h", "type": "HIGHLIGHT", "name": "h", "enabled": true, "config": {"query": "ERR", "color": "#ff0000"}}
        ]));
        let restyled = layers(serde_json::json!([
            {"id": "a2", "type": "FILTER", "name": "f2", "enabled": true, "config": {"query": "ERROR"}},
            {"id": "h2", "type": "HIGHLIGHT", "name": "h2", "enabled": true, "config": {"query": "OR", "color": "#00ff00"}},
            {"id": "r", "type": "ROWTINT", "name": "r", "enabled": true, "config": {"query": "x", "color": "#123456"}}
        ]));
        assert_eq!(canonical_layers_key(&with_render), canonical_layers_key(&restyled));

        // LEVEL 同时影响可见性，其配置变化必须使计划键不同
        let level_error = layers(serde_json::json!([
            {"id": "l", "type": "LEVEL", "name": "l", "enabled": true, "config": {"levels": ["ERROR"]}}
        ]));
        let level_warn = layers(serde_json::json!([
            {"id": "l", "type": "LEVEL", "name": "l", "enabled": true, "config": {"levels": ["WARN"]}}
        ]));
        assert_ne!(canonical_layers_key(&level_error), canonical_layers_key(&level_warn));
    }

    #[test]
    fn relative_time_plan_cache_policy_allows_only_latest_anchor() {
        assert!(layers_allow_cache(&layers_from(serde_json::json!({
            "unit": "hours", "value": "1", "anchor": "latest"
        }))));
        assert!(!layers_allow_cache(&layers_from(serde_json::json!({
            "unit": "hours", "value": "1", "anchor": "now"
        }))));
        assert!(!layers_allow_cache(&layers_from(serde_json::json!({
            "unit": "hours", "value": "1"
        }))));
    }
}

#[cfg(test)]
mod snapshot_tests {
    use super::*;

    #[test]
    fn stale_snapshot_fallback_keeps_line_and_marks_anchor_dangling_without_mutating_state() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app.log");
        fs::write(&path, "alpha\nbeta\n").unwrap();
        let state = AppState::new();
        let mut session =
            Session::open(&state, "f", path.to_str().unwrap(), None).unwrap();
        let anchor = session.anchor_for_line(0).expect("line 0 anchor");
        session.bookmarks.insert(0, "note".into());
        session.bookmark_anchors.insert(0, anchor.clone());

        let fresh = session.to_file_snapshot_with_stale_source("f", false);
        assert_eq!(fresh.bookmarks.len(), 1);
        assert_eq!(fresh.bookmarks[0].line_index, 0);
        assert_eq!(fresh.bookmarks[0].comment, "note");
        assert!(!fresh.bookmarks[0].anchor.as_ref().unwrap().dangling);

        let stale = session.to_file_snapshot_with_stale_source("f", true);
        assert_eq!(stale.line_count, 2);
        assert_eq!(stale.bookmarks.len(), 1);
        assert_eq!(stale.bookmarks[0].line_index, 0);
        assert_eq!(stale.bookmarks[0].comment, "note");
        let stale_anchor = stale.bookmarks[0].anchor.as_ref().unwrap();
        assert!(stale_anchor.dangling);
        assert_eq!(stale_anchor.byte_start, anchor.byte_start);
        assert_eq!(stale_anchor.byte_end, anchor.byte_end);

        // 陈旧视图仅影响 DTO，不改写会话持久化锚点状态；刷新后仍可正常解析。
        assert_eq!(
            session.bookmark_anchors.get(&0).map(|a| a.dangling),
            Some(false)
        );
        let recovered = session.to_file_snapshot_with_stale_source("f", false);
        assert_eq!(recovered.bookmarks[0].line_index, 0);
        assert!(!recovered.bookmarks[0].anchor.as_ref().unwrap().dangling);
    }
}

#[cfg(test)]
mod line_read_tests {
    use super::*;
    use loglayer_core::layers::parse_layers;
    use loglayer_core::plan::compute_plan;
    use serde_json::json;
    use std::io::Write;

    fn open_with_plan(
        content: &str,
        layers_value: Value,
        search: Option<SearchConfig>,
    ) -> (Session, tempfile::NamedTempFile) {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        file.write_all(content.as_bytes()).unwrap();
        file.flush().unwrap();
        let state = AppState::new();
        let mut session =
            Session::open(&state, "f", file.path().to_str().unwrap(), None).unwrap();
        let layers = parse_layers(&layers_value).unwrap();
        let plan = compute_plan(&session.source, &layers, search.as_ref(), None).unwrap();
        session.install_layers(layers, layers_value.to_string());
        session.search_config = search;
        session.replace_result(Arc::new(plan));
        (session, file)
    }

    #[test]
    fn read_visible_lines_filtered_and_unfiltered_match_per_row_reference() {
        let mut content = String::new();
        for i in 0..240u32 {
            if i % 6 == 0 {
                content.push_str(&format!("keep ERROR line={i}\r\n"));
            } else {
                content.push_str(&format!("hidden INFO line={i}\n"));
            }
        }
        let layers = json!([
            {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"keep"}},
            {"id":"t","type":"REPLACE","name":"t","enabled":true,"config":{"find":"line","replace":"row"}}
        ]);
        let (session, _file) = open_with_plan(&content, layers, None);
        assert_eq!(session.visible_len(), 40);
        let reference = |start: u64, count: usize| -> Vec<Value> {
            let total = session.visible_len();
            if count == 0 || start >= total {
                return Vec::new();
            }
            let end = (start + count as u64).min(total);
            let visible = session.result.visible.as_ref().expect("filtered visible");
            (start..end)
                .map(|visual| match visible.select(visual) {
                    Some(physical) => match view_line_text_with_plan(
                        &session.source,
                        session.transform_plan().as_ref(),
                        physical,
                        RENDER_LINE_MAX_BYTES,
                        true,
                    ) {
                        Some(text) => session.rendered_line_json(physical, text),
                        None => Value::Null,
                    },
                    None => Value::Null,
                })
                .collect()
        };
        for (start, count) in [(0u64, 10usize), (5, 20), (35, 10), (40, 5), (0, 0), (100, 5)] {
            assert_eq!(
                session.read_visible_lines(start, count),
                reference(start, count),
                "start={start} count={count}"
            );
        }
        let rows = session.read_visible_lines(0, 4);
        assert_eq!(rows.len(), 4);
        assert!(rows.iter().all(|row| !row.is_null()));
        assert_eq!(rows[0]["content"], "keep ERROR row=0");

        let (plain, _plain_file) = open_with_plan(&content, json!([]), None);
        let expected: Vec<Value> = (10..30)
            .map(|physical| {
                let text = view_line_text_with_plan(
                    &plain.source,
                    plain.transform_plan().as_ref(),
                    physical,
                    RENDER_LINE_MAX_BYTES,
                    true,
                )
                .unwrap();
                plain.rendered_line_json(physical, text)
            })
            .collect();
        assert_eq!(plain.read_visible_lines(10, 20), expected);
        assert!(plain.read_visible_lines(500, 10).is_empty());
        assert!(plain.read_visible_lines(0, 0).is_empty());
    }

    #[test]
    fn read_lines_by_indices_preserves_order_duplicates_bounds_and_preview_limits() {
        let long = format!("prefix {} secret payload\r\n", "x".repeat(400));
        let cjk = format!("{}\n", "中".repeat(120));
        let content = format!("{long}{cjk}secret short\nalpha\n");
        let layers = json!([
            {"id":"t","type":"REPLACE","name":"t","enabled":true,"config":{"find":"secret","replace":"***"}}
        ]);
        let (session, _file) = open_with_plan(&content, layers, None);
        let reference = |indices: &[u64]| -> Vec<Value> {
            let mut out = Vec::new();
            for &idx in indices.iter().take(100) {
                if let Some(text) = view_line_text_with_plan(
                    &session.source,
                    session.transform_plan().as_ref(),
                    idx,
                    PREVIEW_LINE_MAX_BYTES,
                    false,
                ) {
                    out.push(json!({"index": idx, "text": text}));
                }
            }
            out
        };
        let mut mixed = vec![3u64, 0, 3, 999, 1, 2, 0, 4];
        while mixed.len() < 100 {
            mixed.push((mixed.len() % 7) as u64);
        }
        assert_eq!(session.read_lines_by_indices(&mixed), reference(&mixed));
        let mut truncated = vec![2u64; 100];
        truncated.push(1);
        let got = session.read_lines_by_indices(&truncated);
        assert_eq!(got, reference(&truncated));
        assert_eq!(got.len(), 100);
        assert!(got.iter().all(|row| row["index"] == 2));
        assert_eq!(got[0]["text"], "*** short");

        let preview = session.read_lines_by_indices(&[0]);
        assert_eq!(preview.len(), 1);
        let text = preview[0]["text"].as_str().unwrap();
        assert_eq!(text.len(), 200, "预览按 200 字节截断");
        assert!(!text.contains("[truncated]"), "预览不追加截断标记");
        assert!(session.read_lines_by_indices(&[5, 999]).is_empty());
    }

    #[test]
    fn search_results_page_preserves_cap_hidden_flags_order_and_transform() {
        let mut content = String::new();
        for i in 0..600u32 {
            if i % 3 == 0 {
                content.push_str(&format!("keep match target line={i}\n"));
            } else if i % 7 == 0 {
                content.push_str(&format!("hidden match target line={i}\n"));
            } else {
                content.push_str(&format!("other line={i}\n"));
            }
        }
        let layers = json!([
            {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"keep"}},
            {"id":"t","type":"REPLACE","name":"t","enabled":true,"config":{"find":"line","replace":"row"}}
        ]);
        let search = Some(SearchConfig {
            query: "target".into(),
            regex: false,
            case_sensitive: false,
            whole_word: false,
            mode: "highlight".into(),
            include_hidden: true,
        });
        let (session, _file) = open_with_plan(&content, layers, search);
        let matches = &session.effective_matches;
        assert!(matches.count() > 200, "matches={}", matches.count());
        let reference = |start_rank: i64, count: i64| -> Vec<Value> {
            if start_rank < 0 || count <= 0 {
                return Vec::new();
            }
            let start = start_rank as u64;
            let limit = (count as u64).min(200);
            let end = start
                .saturating_add(limit)
                .min(session.effective_matches.count());
            let mut rows = Vec::new();
            for rank in start..end {
                let Some(physical) = session.effective_matches.select(rank) else {
                    continue;
                };
                let (visual, hidden) = match &session.result.visible {
                    None => (physical as i64, false),
                    Some(visible) => {
                        if visible.contains(physical) {
                            (visible.rank_lt(physical) as i64, false)
                        } else {
                            (-1, true)
                        }
                    }
                };
                let content = view_line_text_with_plan(
                    &session.source,
                    session.transform_plan().as_ref(),
                    physical,
                    RENDER_LINE_MAX_BYTES,
                    true,
                )
                .unwrap_or_default();
                rows.push(json!({
                    "rank": rank,
                    "visualIndex": visual,
                    "content": content,
                    "hidden": hidden,
                }));
            }
            rows
        };
        for (start, count) in [
            (0i64, 200i64),
            (0, 730),
            (50, 100),
            (200, 200),
            (-1, 10),
            (0, 0),
            (0, -5),
            (9999, 10),
        ] {
            assert_eq!(
                session.search_results_page(start, count),
                reference(start, count),
                "start={start} count={count}"
            );
        }
        let page = session.search_results_page(0, 730);
        assert_eq!(page.len(), 200, "count 730 必须截断为 200 行");
        assert!(page
            .iter()
            .any(|row| row["hidden"] == true && row["visualIndex"] == -1));
        assert!(page
            .iter()
            .any(|row| row["hidden"] == false && row["visualIndex"].as_i64().unwrap() >= 0));
        assert_eq!(page[0]["rank"], 0);
        assert!(page[0]["content"].as_str().unwrap().contains("row="));
    }

    #[test]
    fn line_read_paths_reuse_precompiled_plans() {
        let content = "keep ERROR line\nkeep INFO line\n";
        let layers = json!([
            {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"keep"}},
            {"id":"t","type":"REPLACE","name":"t","enabled":true,"config":{"find":"line","replace":"row"}},
            {"id":"h","type":"HIGHLIGHT","name":"h","enabled":true,"config":{"query":"ERROR","color":"#ff0000"}}
        ]);
        let search = Some(SearchConfig {
            query: "ERROR".into(),
            regex: false,
            case_sensitive: false,
            whole_word: false,
            mode: "highlight".into(),
            include_hidden: true,
        });
        let (session, _file) = open_with_plan(content, layers, search);
        let render_plan = session.render_plan().clone();
        let transform_plan = session.transform_plan().clone();
        let _ = session.read_visible_lines(0, 10);
        let _ = session.read_lines_by_indices(&[0, 1, 0]);
        let _ = session.search_results_page(0, 10);
        let _ = session.read_display_rows(0, 10);
        assert!(Arc::ptr_eq(&render_plan, session.render_plan()));
        assert!(Arc::ptr_eq(&transform_plan, session.transform_plan()));
    }

    #[test]
    fn line_read_paths_refresh_with_watch_append_and_rewrite() {
        use crate::watch::{compute_refresh, read_meta, take_snapshot, try_commit_refresh};
        use loglayer_core::cancel::CancelToken;
        use std::fs::OpenOptions;

        let mut content = String::new();
        for i in 0..60u32 {
            if i % 6 == 0 {
                content.push_str(&format!("keep ERROR target line={i}\n"));
            } else {
                content.push_str(&format!("hidden INFO line={i}\n"));
            }
        }
        let layers = json!([
            {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"keep"}}
        ]);
        let search = Some(SearchConfig {
            query: "target".into(),
            regex: false,
            case_sensitive: false,
            whole_word: false,
            mode: "highlight".into(),
            include_hidden: true,
        });
        let (mut session, file) = open_with_plan(&content, layers, search);
        assert_eq!(session.visible_len(), 10);

        // append 一行后 watch 刷新：所有读取路径均看到新源/新计划结果。
        {
            let mut handle = OpenOptions::new().append(true).open(file.path()).unwrap();
            handle.write_all(b"keep ERROR target line=60\n").unwrap();
            handle.flush().unwrap();
        }
        let snapshot = take_snapshot(&session);
        let meta = read_meta(file.path()).unwrap();
        let next_gen = session.generation + 1;
        let refresh = compute_refresh(&snapshot, meta, next_gen, &CancelToken::new()).unwrap();
        let watch_job_seq = session.watch_job_seq;
        assert!(try_commit_refresh(
            &mut session,
            &snapshot,
            refresh,
            meta,
            watch_job_seq
        ));
        assert_eq!(session.visible_len(), 11);
        let visible = session.read_visible_lines(9, 2);
        assert_eq!(visible[0]["content"], "keep ERROR target line=54");
        assert_eq!(visible[1]["content"], "keep ERROR target line=60");
        let preview = session.read_lines_by_indices(&[60]);
        assert_eq!(preview[0]["text"], "keep ERROR target line=60");
        let page = session.search_results_page(9, 2);
        assert_eq!(page.len(), 2);
        assert_eq!(page[1]["content"], "keep ERROR target line=60");
        let display = session.read_display_rows(0, 11);
        let Some(loglayer_protocol::DisplayRow::Line { content, .. }) = display[10].as_ref() else {
            panic!("last display row must be a line");
        };
        assert_eq!(content, "keep ERROR target line=60");
        let snapshot_export = session.export_snapshot().unwrap();
        assert_eq!(
            snapshot_export.rows_window(9, 2),
            vec![
                (54, "keep ERROR target line=54".to_string()),
                (60, "keep ERROR target line=60".to_string()),
            ]
        );

        // rewrite 为更小文件后 watch 刷新：读取结果完全切换到新内容。
        std::fs::write(
            file.path(),
            "keep ERROR target fresh\nkeep INFO target fresh2\n",
        )
        .unwrap();
        let snapshot = take_snapshot(&session);
        let meta = read_meta(file.path()).unwrap();
        let next_gen = session.generation + 1;
        let refresh = compute_refresh(&snapshot, meta, next_gen, &CancelToken::new()).unwrap();
        let watch_job_seq = session.watch_job_seq;
        assert!(try_commit_refresh(
            &mut session,
            &snapshot,
            refresh,
            meta,
            watch_job_seq
        ));
        assert_eq!(session.visible_len(), 2);
        let visible = session.read_visible_lines(0, 2);
        assert_eq!(visible[0]["content"], "keep ERROR target fresh");
        assert_eq!(visible[1]["content"], "keep INFO target fresh2");
        assert_eq!(session.read_lines_by_indices(&[0])[0]["text"], "keep ERROR target fresh");
        let page = session.search_results_page(0, 5);
        assert_eq!(page.len(), 2);
        assert_eq!(page[0]["content"], "keep ERROR target fresh");
        let display = session.read_display_rows(0, 2);
        let Some(loglayer_protocol::DisplayRow::Line { content, .. }) = display[1].as_ref() else {
            panic!("fresh display row must be line");
        };
        assert_eq!(content, "keep INFO target fresh2");
        assert_eq!(
            session.export_snapshot().unwrap().rows_window(0, 2),
            vec![
                (0, "keep ERROR target fresh".to_string()),
                (1, "keep INFO target fresh2".to_string()),
            ]
        );
    }
}
