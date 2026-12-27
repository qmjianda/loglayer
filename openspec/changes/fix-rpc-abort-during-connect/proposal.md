# Proposal

## Why

`RpcClient.call` 只在 `await this.connect()` 之前检查 `options.signal?.aborted`；若请求在等待建连期间被 `AbortController.abort()` 取消：

- await 返回后不再检查 abort；
- 随后 `addEventListener('abort', onAbort, { once: true })` 附加到已 aborted 的 signal 不会补发事件；
- 结果请求帧仍被发送并等待服务端响应，Promise 不会以 `cancelled` 拒绝，也不会发送取消帧。

WebSocket 首次建连/断线重连期间，面板切换/搜索输入清理/组件卸载触发的 `syncAll`、watch 轮询 AbortController 取消失效，旧请求可能在重连成功后继续发出并产生后台重算/迟到错误，违反 `bridge-client-transport` 取消分类与 `search-debounce` 在途请求取消语义。

先红：`client.test.ts` 新增「建连等待期间 abort 立即取消请求且建连后不发送请求帧」；初始 abort 后打开 socket，调用一直 pending（30ms 超时返回 `"timeout"`，期望 `cancelled` 且 `sent` 为空）。

## What Changes

- 新增 `RpcClient.awaitConnection(signal, method)`：建连 Promise 与 `signal` abort 竞速；建连等待期间 abort 立即以 `RpcClientError('cancelled')` 拒绝，不等待建连完成；建连完成后如信号已 abort 也不发送。
- `call()` 改用该方法；捕获错误时保留 `cancelled` 分类不被包装为 `connection_lost`；建连成功后发送前再次检查 `signal.aborted`。
- 新增前端传输测试覆盖等待建连期间 abort 立即取消且不发送请求帧；既有建连超时/断线重连/已发送请求取消测试保持通过。

## Capabilities

### Modified Capabilities

- `bridge-client-transport`：请求在建连等待期间收到 AbortSignal 取消时必须立即以 `cancelled` 拒绝且不得发送请求帧。

## Impact

- 前端传输：`frontend/src/rpc/client.ts`、`frontend/src/rpc/client.test.ts`
- 无协议/Rust 变化、不改版本号。
