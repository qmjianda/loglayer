# Proposal

## Why

`bridge_client` 的 `post/get/put` 不检查 `res.ok`，直接 `res.json()`，HTTP 500/非 JSON 会以难以定位的解析错误进入业务层；`useSearch` 同时静态与动态导入 `bridge_client`，构建时产生混合导入警告且拆包无效。

## What Changes

- 新增 `BridgeHttpError`（status/endpoint）与 `requestJson`：非 2xx 或非 JSON 抛出带上下文的错误。
- `WebBridge.post/get/put` 统一走 `requestJson`。
- `useSearch` 改为顶部静态导入 `getSearchMatchIndex/getNearestSearchRank`，删除两处动态 `import()`。
- 新增 `frontend/src/bridge_client.test.ts` 覆盖 500、非 JSON、成功三条路径。
- `readProcessedLines` 等既有包装仍保留“失败返回空”的渲染容错，不改变 UI 行为。

## Capabilities

### New Capabilities

- `bridge-client-transport`: bridge REST 请求的 HTTP 错误、非 JSON 响应与导入契约。

### Modified Capabilities

（无）

## Impact

- `frontend/src/bridge_client.ts`
- `frontend/src/hooks/useSearch.ts`
- 新增 `frontend/src/bridge_client.test.ts`
