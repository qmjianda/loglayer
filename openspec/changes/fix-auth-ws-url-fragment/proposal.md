# Proposal

## Why

前端 `utils/auth.ts::authWebSocketUrl` 与后端 `url_with_token` 同源问题：直接在 baseUrl 末尾追加 `?token=`/`&token=`，未识别 `#fragment`；当 WebSocket 地址含 fragment 时 token 会落入 fragment 内，浏览器不会作为查询参数发送，导致连接鉴权失败（401/1008）。

先红：`auth.test.ts` 新增 fragment 用例，`authWebSocketUrl('ws://127.0.0.1:12345/rpc?x=1#frag')` 当前输出 `...#frag&token=abc123`（期望 `...?x=1&token=abc123#frag`）。

## What Changes

- `authWebSocketUrl` 按首个 `#` 拆分 base 与 fragment，在 base 上按是否已有 `?` 追加编码后的 token 查询参数，再拼回 fragment；既有无 fragment 行为不变。
- 新增前端测试覆盖已有查询参数+fragment 与仅 fragment 场景。

## Capabilities

### Modified Capabilities

- `local-access-security`：前端 WebSocket URL 追加令牌查询参数时置于 fragment 之前。

## Impact

- 前端：`frontend/src/utils/auth.ts`、`frontend/src/utils/auth.test.ts`
- Rust/协议无变化、不改版本号。
