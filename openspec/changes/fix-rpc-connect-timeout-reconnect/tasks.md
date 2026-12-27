# Tasks

## 1. 复现（红）

- [x] 1.1 `client.test.ts` 新增建连超时用例；初始超时后状态仍 `connecting` 且不创建新 socket。

## 2. 实现

- [x] 2.1 超时回调复用连接丢失流程：`failOpen` + `teardownSocket` + `rejectAllPending` + 非手动关闭时 `scheduleReconnect`。
- [x] 2.2 `teardownSocket` 先摘除 `this.ws` 再 close，防止同步 `onclose` 重复调度。

## 3. 验证

- [x] 3.1 目标 vitest 9 passed；`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build` 全绿。
- [x] 3.2 `openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
