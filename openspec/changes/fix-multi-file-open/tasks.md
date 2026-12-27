# Tasks

## 1. 复现（红）

- [x] 1.1 `useFileManagement.test.tsx` 新增多文件打开用例；初始 `openFile` 仅调用 1 次（期望 3 次）。
- [x] 1.2 新增非首个文件失败隔离用例。

## 2. 实现

- [x] 2.1 `addNewFiles` 为全部新增文件登记 opening/loading 并逐个发起 `requestBackendOpen`，仅第一个激活。
- [x] 2.2 每个文件独立处理成功/普通失败/非法检查结果。

## 3. 验证

- [x] 3.1 目标 vitest 32 passed；`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build` 全绿。
- [x] 3.2 `openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
