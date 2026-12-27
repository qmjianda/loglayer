# Proposal

## Why

`RpcClient::openSocket` 建连超时时只 `failOpen` + `teardownSocket(socket)`：

- `teardownSocket` 先把 `this.ws = null` 再 `socket.close()`，随后触发的 `onclose` 因 `this.ws !== socket` 早退，不会 `scheduleReconnect()`；
- 超时回调自身也没有 `setState` / `scheduleReconnect`，连接状态永久停在 `connecting`（或重连中的 `reconnecting`）；
- 自动重连 timer 回调的 catch 仅在 `connectionState === 'disconnected'` 时继续重试，于是重连链一旦遇到一次建连超时便永久中断。

用户可感知：首次连接握手超时（代理/服务端未及时 upgrade）界面一直“连接中”，不会自动重试；断线后的某次重连超时也会让自动重连彻底停止。违反 `ws-reconnect-recovery`「断线后重试成功并触发 reconnected」及连接恢复语义。

先红：新增 `client.test.ts` 用例「建连超时后拒绝请求并继续自动重连而非卡在 connecting」；初始超时后 `client.state === 'connecting'`（期望 `reconnecting`），且推进时间后不会创建新 socket。

## What Changes

- `openSocket` 超时回调与 `onclose` 一致：`failOpen(error)` 后 `teardownSocket`、`rejectAllPending(error)`，未手动关闭时调用 `scheduleReconnect()`，并支持手动 close 后超时保持 `disconnected`。
- `teardownSocket` 先摘除当前 `this.ws` 再 `socket.close()`，避免 close 同步触发 `onclose` 时重复调度重连。
- 新增前端测试验证：首次建连超时拒绝 `connection_lost`、状态转 `reconnecting`、延迟后创建新 socket；已连接后掉线且重连 socket 再次超时仍继续下一轮自动重连。

## Capabilities

### Modified Capabilities

- `ws-reconnect-recovery`：WebSocket 建连超时视为连接丢失，必须进入/继续自动重连流程，不得停留在 connecting/reconnecting；手动关闭时保持 disconnected。

## Impact

- 前端传输：`frontend/src/rpc/client.ts`、`frontend/src/rpc/client.test.ts`
- 无协议/Rust 变化、不改版本号。
