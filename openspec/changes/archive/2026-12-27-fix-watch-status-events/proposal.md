# Proposal

## Why

文件监视状态变化（`watch_state`）会改变会话快照与订阅者投影，但 `spawn_watch_job` 的事件发布不一致：

1. **快速路径恢复漏发事件**：文件删除/移走后状态变为 `unavailable` 并广播 `FileWatchUpdated`；原样恢复（同一 inode/size/mtime）走未变化快速路径时虽把 `watch_state` 置回 `ready` 并递增 `session.revision/sequence`，却未广播 `FileWatchUpdated`，订阅者（重连/另一连接/工作区投影）保持陈旧的 unavailable 状态，直到再次请求快照。
2. **重复 unavailable 冗余事件**：文件持续不可访问期间每次轮询都会广播相同状态的 `FileWatchUpdated`（状态未变化、revision 未递增），订阅者收到无意义重复事件。

先红：新增宿主测试 `watch_status_transitions_emit_events_without_duplicates`：
- 移走文件后重复 `CheckFileWatch`，第二次仍收到重复的 `FileWatchUpdated`（期望无事件）；
- 原样移回后快速路径恢复 ready，未收到 `FileWatchUpdated`（期望恰好一条且 revision/sequence 递增）。

## What Changes

- `spawn_watch_job` 读取元数据失败分支：仅在 `watch_state` 实际变为 `unavailable` 时广播 `FileWatchUpdated`；已处于 unavailable 或快照已过期时不广播，只返回当前状态。
- 未变化快速路径：恢复 `ready`（unavailable -> ready）时在校验文件实例/版本/身份一致后递增 revision/sequence 并广播 `FileWatchUpdated`；状态未变化不广播。
- 保持快速路径响应与 `GetFileInfo`/诊断一致；不改变 RPC 类型/协议。

## Capabilities

### Modified Capabilities

- `incremental-file-watch-tail`：监视状态实际变化（含快速路径恢复）必须发布状态事件，重复同状态检查不得产生冗余事件。

## Impact

- 本地宿主：`crates/loglayer-local/src/host.rs`
- 协议/前端无变化、不改版本号。
