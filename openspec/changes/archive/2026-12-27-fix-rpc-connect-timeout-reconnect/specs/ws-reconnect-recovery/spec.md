# Spec Delta

## ADDED Requirements

### Requirement: WebSocket 建连超时继续自动重连

RPC 客户端建连（含首次连接与断线后的重连尝试）超过 `connectionTimeoutMs` 时 MUST 视为连接丢失：拒绝本次建连等待并携带 `connection_lost` 分类，关闭超时 socket，清理在途请求；在未手动关闭且启用自动重连且未超过重连次数上限时 MUST 调度下一次重连并使连接状态进入 `reconnecting`，MUST NOT 停留在 `connecting`/`reconnecting` 而不再重试。重连 socket 再次超时 MUST 继续后续重连直到达到上限后转为 `disconnected`。手动关闭后超时回调 MUST 保持 `disconnected` 且不调度重连。

#### Scenario: 首次建连超时后继续重连

- **WHEN** 客户端发起请求触发建连，`connectionTimeoutMs` 到期时 socket 仍未打开
- **THEN** 请求以 `connection_lost` 拒绝且超时 socket 被关闭
- **AND** 连接状态变为 `reconnecting`，经过重连基础延迟后创建新的 socket 尝试连接

#### Scenario: 重连尝试再次超时

- **WHEN** 断线后创建的重连 socket 也未在超时时间内打开
- **THEN** 状态保持 `reconnecting` 并按退避延迟继续创建下一次重连 socket
- **AND** 达到 `maxReconnectAttempts` 后才转为 `disconnected`
