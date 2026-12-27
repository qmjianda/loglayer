# Spec Delta

## ADDED Requirements

### Requirement: 建连等待期间支持 AbortSignal 立即取消

RPC 客户端 `call` 在等待 WebSocket 建连（首次连接或自动重连）期间若 `AbortSignal` 触发 abort，MUST 立即以 `RpcClientError` 的 `cancelled` 分类拒绝，MUST NOT 等待建连完成/超时，也 MUST NOT 在随后建连成功时发送该请求帧；`cancelled` 错误 MUST NOT 被包装为 `connection_lost`。建连完成与发送请求帧之间的竞态窗口内已 abort 的请求同样 MUST 不发送。

#### Scenario: 等待建连期间 abort

- **WHEN** 客户端发起 `call({kind:"ping"}, {signal})` 触发建连，socket 尚未 open 时调用 `controller.abort()`
- **THEN** `call` 立即以 `kind="cancelled"` 拒绝
- **AND** 随后 socket open 时不发送任何 request 帧（`sent` 为空）

#### Scenario: 建连完成后正常请求保持不变

- **WHEN** 未取消的请求等待建连成功
- **THEN** 正常发送请求帧并解析服务端响应；既有断线重连与超时行为保持不变
