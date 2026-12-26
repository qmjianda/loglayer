# Tasks

## 1. 复现（红）

- [x] 1.1 `LogRow.test.tsx` 新增重叠高亮用例：搜索 `ERR` 与图层 `ERROR` 得到重复文本；部分重叠 `[0,4)`/`[2,6)` 得到 `abcdcdef`；同区间保留前段红色。

## 2. 实现

- [x] 2.1 `mergeHighlights` 改为端点扫描 + 优先级大顶堆（O(k log k)），逐基本区间选取最后输入的覆盖段，输出连续非重叠分段并合并相邻同样式。
- [x] 2.2 补充搜索位于图层段内部仍可见的用例。

## 3. 验证

- [x] 3.1 `npx vitest run frontend/src/components/logViewer/LogRow.test.tsx` 6 passed。
- [x] 3.2 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build`、`npm test` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
