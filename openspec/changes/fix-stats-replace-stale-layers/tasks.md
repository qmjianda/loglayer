# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `frontend/src/utils/layerStats.test.ts`；旧合并语义下新快照仅含 `l1` 时 `search` 残留，断言失败。

## 2. 实现

- [x] 2.1 `applyStatsFinished` 保留其它字段并整体替换 `layerStats`（浅拷贝）；`App.tsx` 接入。

## 3. 验证

- [x] 3.1 目标 vitest 转绿。
- [x] 3.2 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
