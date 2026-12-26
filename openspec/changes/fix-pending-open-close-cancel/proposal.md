# Proposal

## Why

`revisioned-workspace-state` 要求「索引期间关闭文件：索引任务被取消并释放资源，不向已关闭会话提交结果」。但原生宿主 `OpenFile` 在校验/索引期间尚未把会话写入 `sessions`，`CloseFile` 只查询 `sessions`，因此：

1. 索引期间的 `CloseFile` 返回 `Ack { ok: false }`，没有取消进行中的打开任务；
2. `OpenFile` 任务完成后仍发送 `HostMsg::CommitOpen`，把用户已关闭的文件重新提交进会话并广播 `FileLoaded` 事件；
3. 同一 `file_id` 的并发重开也不会取消前一个打开任务，两个任务竞争提交，旧结果可能覆盖新结果。

先红：新增 `host::tests::close_while_open_in_flight_cancels_and_does_not_commit`，初始失败：关闭返回 `ok: false` 且打开任务随后提交文件。

## What Changes

- `AppState` 新增 `pending_opens: Mutex<HashMap<String, PendingOpen>>`（`request_id` + `CancelToken`），跟踪进行中的异步打开任务。
- `OpenFile` 在派发阻塞任务前 `register_pending_open`（同 `file_id` 旧任务立即取消），任务完成时检查 RPC 取消令牌与 open 取消令牌：取消则 `cleanup_failed_open` 并清理 pending，不发送提交。
- `CloseFile` 先取消并移除对应 pending open（返回 `Ack { ok: true }`），再按原逻辑关闭已打开会话。
- `CommitOpen` 消息携带 `open_request_id`；actor 仅在 pending 记录仍匹配时移除并提交，否则清理失败会话并返回取消错误（迟到/被取代的打开不污染会话）。所有错误/取消路径清理 pending 记录避免泄漏。
- 新增宿主回归测试覆盖 50 万行大文件打开中关闭：关闭被接受、打开返回错误、快照无该文件。

## Capabilities

### Modified Capabilities

- `revisioned-workspace-state`：进行中的文件打开必须可被 `CloseFile`/同 id 重开取消，取消后打开任务不得提交会话或发出加载事件。

## Impact

- 本地宿主：`crates/loglayer-local/src/state.rs`、`crates/loglayer-local/src/host.rs`
- 协议/前端无变化、不改版本号。
