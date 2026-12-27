# Tasks

## 1. 复现（红）

- [x] 1.1 `colors.test.ts` 新增脏数据规范化用例；初始返回大小写混合、重复且 11 条（期望小写去重前 8 条）。

## 2. 实现

- [x] 2.1 `normalizeRecentColors` 逐条 `normalizeColor` 转小写、Set 去重并截断 `RECENT_COLORS_LIMIT`。

## 3. 验证

- [x] 3.1 目标 vitest 9 passed；`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build` 全绿。
- [x] 3.2 `openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
