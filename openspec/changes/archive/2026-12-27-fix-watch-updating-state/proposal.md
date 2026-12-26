# Proposal

## Why

`WatchState::Updating` 在协议与前端（`useFileWatch`/`LogViewer`/`StatusBar`）中均已支持并在刷新期间展示“更新中”，但后端 `spawn_watch_job` 从未在开始实际刷新时把会话状态置为 `updating` 或广播事件：

- 大文件截断/轮转/追加后 `CheckFileWatch` 在后台重建索引/计划期间，`GetFileInfo`/诊断/订阅者仍看到旧的 `ready`，界面无法区分“更新中”与“已同步”；
- 违反 `incremental-file-watch-tail`「刷新状态清晰且不中断阅读：以文字区分更新中、已更新和暂时无法更新」。

先红：新增 `watch_refresh_publishes_updating_state_then_ready`：追加文件后调用 `CheckFileWatch`，当前仅收到 `[(Ready, 1, 1)]`（期望顺序 `Updating -> Ready`）。

## What Changes

- `spawn_watch_job` 在确认需要刷新并登记 `watch_job_seq` 后：若当前状态非 `Updating`，置为 `Updating`、递增 `session.revision/sequence` 并广播 `FileWatchUpdated`；保留旧内容视图不中断阅读。
- 成功提交仍由 `try_commit_refresh` 置 `Ready` 并广播；刷新失败/取消时新增 `restore_watch_ready_after_failure`，仅当本任务仍是当前会话/源版本/`watch_job_seq` 且状态仍为 `Updating` 时恢复 `Ready`、递增 revision/sequence 并广播，避免永久停留在 updating；被新任务取代时由新任务负责。
- 保持快速路径未变化/不可访问/恢复语义与既有事件去重逻辑。

## Capabilities

### Modified Capabilities

- `incremental-file-watch-tail`：实际监视刷新期间会话状态与事件必须经历 `updating -> ready`（或失败后恢复），且状态变更带递增 revision/sequence。

## Impact

- 本地宿主：`crates/loglayer-local/src/host.rs`
- 协议/前端无变化、不改版本号。
