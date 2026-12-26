# Proposal

## Why

`dispatch_mutation` 的 `SetFileEncoding` 分支忽略传入的 RPC 取消令牌，另行创建 `CancelToken::new()` 存入 `session.active_cancel`，且 `CommitEncoding` 提交消息不携带/校验取消状态：

- 客户端发送 RPC Cancel（或连接关闭由服务端取消所有在途请求）后，编码切换任务仍继续运行并提交新源/编码，返回 `Ack { ok: true }`（RPC 层会因 token 取消返回 `cancelled` 但状态已被修改）；
- 违反 `revisioned-workspace-state`「查询任务取消与替换：旧请求 MUST NOT 提交结果」与状态一致性原则。

先红：新增宿主测试 `cancel_during_encoding_switch_does_not_commit`：大文件 `SetFileEncoding(utf-8→gbk)` 在 dispatch 登记活跃令牌后取消 RPC token，当前返回 `Ok((_, Ack { ok:true }))` 并提交 `gbk`（期望返回 `Cancelled` 且编码保持 `utf-8`）。

## What Changes

- `SetFileEncoding` 复用传入的 RPC `cancel` 令牌作为 `session.active_cancel`（替换并取消旧任务），使 RPC Cancel/连接关闭作用于编码切换任务与后续 `compute_plan`。
- `HostMsg::CommitEncoding` 携带 `cancel` 令牌，actor 在提交前检查已取消则返回 `Cancelled` 且不修改会话；取消后的新源/计划直接丢弃。
- 保留既有新请求取代旧请求的 job_seq 栅栏和失败原子性。

## Capabilities

### Modified Capabilities

- `revisioned-workspace-state`：编码切换请求必须响应 RPC 取消，取消/过期结果不得提交状态。

## Impact

- 本地宿主：`crates/loglayer-local/src/host.rs`
- 协议/前端无变化、不改版本号。
