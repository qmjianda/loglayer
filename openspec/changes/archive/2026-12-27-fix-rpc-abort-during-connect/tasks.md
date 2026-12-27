# Tasks

## 1. 复现（红）

- [x] 1.1 `client.test.ts` 新增建连等待期间 abort 用例；初始 30ms 超时仍 pending（期望 cancelled）。

## 2. 实现

- [x] 2.1 新增 `awaitConnection` 让建连 Promise 与 abort 竞速；`call` 保留 `cancelled` 分类并在发送前二次检查 abort。

## 3. 验证

- [x] 3.1 目标 vitest 10 passed；`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build` 全绿。
- [x] 3.2 `openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
