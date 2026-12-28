# Proposal

## Why

热路径读取、视图计划与书签读写已通过共享源基线栅栏在外部改写/替换后、监视刷新提交前拒绝基于旧索引处理新字节，但文件元数据快照入口仍未接入：

- `GetFileInfo`（无锁读路径与 actor 分支）直接调用 `file_snapshot`，外部同 inode 原地改写后仍成功返回，读者无法得知快照已陈旧。
- `GetSnapshot`/事件快照经 `AppState::workspace_snapshot` 构造 `FileSnapshot` 时直接调用 `bookmarks_dto()`，在陈旧源上使用旧行索引映射新映射字节重新解析书签锚点，可把旧书签从第 0 行误重定位到新字节的第 1 行，并输出带新字节偏移、`dangling=false` 的锚点，破坏快照内部一致性。刷新后 `FileLoaded` 虽会纠正，但重连快照/元数据读取窗口内会向用户展示错误书签位置。

## What Changes

- 将共享源基线栅栏 `ensure_source_baseline_for_read` 从 `host.rs` 迁到 `state.rs`，作为所有会话源读取/快照入口的单一防线。
- 新增 `AppState::file_snapshot_checked`：`GetFileInfo` 在两个分派路径（读路径与 actor 变更分派）统一使用；陈旧源返回可静默丢弃的 `stale`（`reason=file_view_unavailable`），安全追加仍可服务旧快照，缺失文件返回 `not_found`。
- `Session::to_file_snapshot_with_stale_source`：陈旧源构造快照时跳过锚点解析，保留旧行号并将已有锚点标记为悬空（`dangling=true`），不读取新版本字节；`AppState::file_snapshot`/`workspace_snapshot` 在构造时校验基线并使用该安全路径。
- 新增先红后绿宿主回归：陈旧源上 `GetSnapshot` 不再把第 0 行书签重定位到新字节第 1 行、锚点标记悬空且行数保持旧版本；`GetFileInfo` 返回 `stale`；纯追加时 `GetFileInfo` 仍成功；`CheckFileWatch` 刷新后 `GetFileInfo` 恢复并按新源重定位书签。

## Capabilities

### Modified Capabilities

- `revisioned-workspace-state`：新增「文件元数据快照校验源基线且陈旧时不跨版本解析书签锚点」Requirement。

## Impact

- 宿主：`crates/loglayer-local/src/state.rs`、`crates/loglayer-local/src/host.rs`
- 无协议/前端/README/HelpPanel/版本号/依赖变化。
