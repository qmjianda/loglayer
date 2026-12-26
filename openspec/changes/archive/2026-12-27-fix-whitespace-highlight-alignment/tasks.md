# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `frontend/src/components/logViewer/LogRow.test.tsx`：`showWhitespace` 下搜索高亮和引擎段在 tab 之后均错位（实际 `<mark>` 文本 `·ERRO`、高亮 span 文本 `→ bo`）。

## 2. 实现

- [x] 2.1 `LogRow.tsx` 高亮段先在原始 `content` 坐标合并。
- [x] 2.2 开启 `showWhitespace` 时通过 `mapSegmentsToDisplay` 将段起止偏移映射到 tab 展开后的显示坐标（无 tab 直接复用，不新增逐行映射表）。

## 3. 验证

- [x] 3.1 `npx vitest run frontend/src/components/logViewer/LogRow.test.tsx` 2 passed。
- [x] 3.2 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build`、`npm test` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
