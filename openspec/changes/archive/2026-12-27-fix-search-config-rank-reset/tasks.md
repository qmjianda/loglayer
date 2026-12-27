# Tasks

## 1. 复现（红）

- [x] 1.1 `searchStore.test.ts` 新增配置变化重置用例；初始 rank 仍 90。
- [x] 1.2 `useSearch.test.ts` 新增同查询配置切换与匹配总数收缩用例；初始 rank 仍 90。

## 2. 实现

- [x] 2.1 `setConfig` 检测实际配置变化并重置当前匹配 rank/index。
- [x] 2.2 `useSearch` 在 `searchMatchCount` 收缩且 rank 越界（或归零）时重置当前匹配，上下文切换不误重置。

## 3. 验证

- [x] 3.1 目标 vitest 35 passed；`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build` 全绿。
- [x] 3.2 `openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
