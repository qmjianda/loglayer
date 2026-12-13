# Design

## Context

`WebBridge.post/get/put` 直接 `return res.json()`；`readProcessedLines` 在 catch 中返回 `[]`，UI 层已有容错。`useSearch` 两处动态导入仅为了拿两个函数，与 App 的静态导入并存，Vite 无法拆包。

## Decisions

1. **`requestJson` 统一传输**
   - 非 2xx：`BridgeHttpError(status, endpoint)`。
   - 2xx 非 JSON：同一错误类型，消息区分。
   - `post/get/put` 只负责构造 `RequestInit` 并调用它。

2. **保留既有包装的容错**
   - `readProcessedLines` 等仍 catch 并返回空数组/默认值，避免 UI 因一次请求失败白屏；错误日志包含 endpoint/status。
   - 本次不改变 UI 层“失败可重试”的策略。

3. **静态导入**
   - `useSearch` 顶部导入两个函数，删除动态 import；构建不再产生混合导入警告。

## Test Strategy

- `bridge_client.test.ts`：mock `fetch`，覆盖 500、非 JSON、成功。
- `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm test`、`npm run build` 检查拆包警告消失。
- e2e 58 例回归。

## Risks / Trade-offs

- **行为变化**：非 2xx 现在抛出而非返回错误 JSON；多数调用方已有 catch，e2e/单测会暴露未覆盖路径。
- **非 JSON 2xx**：后端理论上不会返回；抛出便于定位。
