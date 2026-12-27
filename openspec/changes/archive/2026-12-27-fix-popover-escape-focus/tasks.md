# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `BookmarkPopover.test.tsx` 按钮聚焦 Escape/aria-modal/焦点归还用例；旧代码失败。
- [x] 1.2 新增 `SavePresetPopover.test.tsx` 按钮聚焦 Escape/全局隔离/dialog 语义/焦点归还用例；旧代码失败。

## 2. 实现

- [x] 2.1 新增共享 Hook `usePopoverDismiss`（根容器 Escape 拦截 + 触发焦点归还）。
- [x] 2.2 `BookmarkPopover` 接入 Hook、移除 textarea 重复 Escape、补 `aria-modal="true"`。
- [x] 2.3 `SavePresetPopover` 接入 Hook、补 dialog 语义与按钮 `type="button"`。

## 3. 验证

- [x] 3.1 目标组件测试先红后绿（10 passed）。
- [x] 3.2 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build` 通过。
- [x] 3.3 同族扫描所有 Escape/dialog 入口并记录结论（见 design.md）。
- [x] 3.4 `openspec-cn validate --strict` 通过并归档到主规范。
- [x] 3.5 推送分支、CI + light E2E 全绿后合并 PR。
