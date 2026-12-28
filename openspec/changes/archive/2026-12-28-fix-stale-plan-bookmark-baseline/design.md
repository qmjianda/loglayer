# Design

- **根因**：`ensure_source_baseline_for_read`（轮 20）只接入行内容/统计的读命令，未覆盖同一会话源快照的派生计算与书签锚点入口。外部替换/同大小原地改写后、`CheckFileWatch` 刷新前，这些入口仍按旧行索引读取已被改写的新映射字节或旧文件内容，产生混合计划/锚点/统计并可能持久化错误书签。
- **共享防线**：继续复用 `Session::source_baseline_state()`（O(1) 元数据比较；仅元数据变化且有界采样一次旧前缀指纹并按 `WatchMeta` 缓存安全追加结果）与 `host::ensure_source_baseline_for_read`，不新增独立判定逻辑。
- **入口与栅栏**：
  - `spawn_plan_job`（`ApplyView`/`Search` 唯一共享入口）：持会话锁校验基线，陈旧时回 `stale`（附 `requestId`/`fileId`/`reason=file_view_unavailable`）且不推进 `job_seq`、不替换 `active_cancel`、不查计划缓存。
  - `CommitPlan`：在既有 `job_seq`/generation 栅栏后校验基线；陈旧时清当前任务 `active_cancel`、不提交 `layers`/`search_config`/`plan`、不写 `plan_cache`、不广播 `PipelineFinished`/触发统计；返回 `stale`。
  - `SetDecorations` / `ToggleBookmark` / `UpdateBookmarkComment`：持锁变更前校验基线，陈旧直接回 `stale`，不写内存/持久化文档、不广播事件。
  - `GetBookmarks` / `GetNearestBookmarkIndex` / `GetNearestBookmarkPhysical`：解析锚点前校验基线，陈旧返回 `stale`。
  - `spawn_stats_job`：启动与发布前校验基线，陈旧时静默放弃该次后台统计，避免发布混合 `StatsFinished`。
- **语义保持**：
  - 安全追加（同身份增长且旧前缀一致）返回 `SafeAppend`，不拦旧快照上的计划/书签/统计；`CheckFileWatch` 刷新后切到新版本。
  - 元数据未变化时仅一次 O(1) `stat`，常驻热路径预算不变；只在元数据变化时做有界采样。
  - 前端既有逻辑将 `stale` 视为可静默丢弃的过期视图，监视刷新后重新同步。
- **未纳入本轮的同源入口**：仅索引/rank 的命令（`GetSearchMatchesRange`、`GetSearchMatchIndex/Physical`、`GetNearestSearchRank*`、`PhysicalToVisualIndex`、`VisualToPhysicalIndex`）不读取源字节；`GetFileInfo`/工作区快照只返回元数据与书签 DTO，其锚点解析仍用会话快照（记录为候选 P2）；`ClearBookmarks` 不读取源内容。
- **验证**：先红宿主回归证明旧实现 `ApplyView` 在陈旧源上返回 `Ack`；修复后全部 `stale` 且刷新恢复；安全追加回归锁定不误伤。随 `cargo test --workspace` 与 CI Rust ubuntu/windows 常规门禁执行。
