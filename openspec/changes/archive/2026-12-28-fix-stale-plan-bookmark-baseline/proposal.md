# Proposal

## Why

热路径读取已通过 `ensure_source_baseline_for_read` 在外部改写/替换后、监视刷新提交前拒绝混合视图，但同一源快照的其余消费入口仍未接入该防线：

- `ApplyView` / `Search` 经 `spawn_plan_job` 基于旧 `SourceFile` 行索引计算计划，外部同大小原地改写后会把旧索引切分新字节得到的混合结果提交为当前视图；计划缓存命中也会直接返回陈旧结果。计算期间发生改写同样会在 `CommitPlan` 提交混合计划。
- `SetDecorations` 直接改写渲染层并广播基于旧来源的计数/布局。
- `GetBookmarks`、`GetNearestBookmark*` 解析书签锚点、`ToggleBookmark`/`UpdateBookmarkComment` 解析/创建/持久化锚点时读取旧索引对应的映射字节，可能返回错误定位或写入错误锚点。
- `spawn_stats_job` 后台图层统计同样读取会话源快照，可能发布混合统计。

这些都违反 `revisioned-workspace-state`「版本化快照与过期结果丢弃」与既有热路径基线栅栏要求，必须在刷新前返回可静默丢弃的 `stale`，纯追加旧前缀一致时仍可服务旧快照。

## What Changes

- `spawn_plan_job` 入口对会话源基线做共享栅栏校验：陈旧时直接回 `stale`（带 `reason=file_view_unavailable`），不递增 `job_seq`、不取消在途任务、不命中/写入计划缓存。
- `CommitPlan` 提交前再次校验源基线：计算期间源被改写/替换时清理当前任务 `active_cancel`、丢弃计划（不写 `session`/`plan_cache`/事件）并返回 `stale`。
- `SetDecorations`、`ToggleBookmark`、`UpdateBookmarkComment` 在变更前校验基线，陈旧时拒绝且不修改会话/持久化状态；`GetBookmarks`、`GetNearestBookmarkIndex`、`GetNearestBookmarkPhysical` 解析锚点前校验基线并返回 `stale`。
- `spawn_stats_job` 启动与发布前校验基线，陈旧时不计算/不发布 `StatsFinished`。
- 新增先红后绿宿主回归：同大小原地改写后视图/搜索/装饰/书签读写与最近书签全部返回 `stale`，刷新后恢复且拒绝期间未污染书签；纯追加场景计划/装饰/书签仍可用。

## Capabilities

### Modified Capabilities

- `revisioned-workspace-state`：新增「视图计划、装饰与书签操作校验源基线」Requirement。

## Impact

- 宿主：`crates/loglayer-local/src/host.rs`
- 无协议/前端/README/HelpPanel/版本号/依赖变化。
