# Spec Delta

## ADDED Requirements

### Requirement: 前端 WebSocket 访问 URL 令牌位于 fragment 之前

`authWebSocketUrl` 在存在访问令牌时 MUST 将编码后的 `token` 查询参数插入到 `#fragment` 之前（已有查询参数用 `&` 连接，无查询参数用 `?` 连接），再拼回 fragment；不得将 token 追加到 fragment 之后导致浏览器不发送凭据。无令牌/无 fragment 行为保持不变。

#### Scenario: 查询参数与 fragment 共存

- **WHEN** 令牌为 `abc123` 且 `authWebSocketUrl('ws://127.0.0.1:12345/rpc?x=1#frag')` 被调用
- **THEN** 返回 `ws://127.0.0.1:12345/rpc?x=1&token=abc123#frag`

#### Scenario: 仅 fragment

- **WHEN** `authWebSocketUrl('ws://127.0.0.1:12345/rpc#frag')` 被调用
- **THEN** 返回 `ws://127.0.0.1:12345/rpc?token=abc123#frag`
