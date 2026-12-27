# Tasks

## 1. 复现（红）

- [x] 1.1 `SearchPanel.test.tsx` 新增未定义 Alt 组合用例；初始 `fireEvent.keyDown` 返回 false（被 preventDefault）。

## 2. 实现

- [x] 2.1 `SearchPanel.handleKeyDown` 仅在 KeyC/KeyW/KeyR 命中分支内 `preventDefault`。

## 3. 验证

- [x] 3.1 目标 vitest 13 passed；`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build` 全绿。
- [x] 3.2 `openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
