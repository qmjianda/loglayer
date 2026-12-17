# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `useUIState.test.ts`：输入框内 Ctrl+Z / Ctrl+Shift+Z / Ctrl+Y 不触发图层 undo/redo，也不 preventDefault。
- [x] 1.2 `useUIState.test.ts`：输入框内 Ctrl+G 不打开跳转行、F2 不触发书签导航。
- [x] 1.3 `useUIState.test.ts`：非输入态 Ctrl+Z/Ctrl+G 仍正常工作（回归）。
- [x] 1.4 运行新增测试确认失败（红）。

## 2. 实现

- [x] 2.1 `useUIState.ts` 为 Ctrl+Z/Y、Ctrl+G、F2 增加 `!isInput` 守卫。

## 3. 验证

- [x] 3.1 目标 vitest、tsc、lint、format:check、build 全绿。
- [x] 3.2 全量 vitest、pytest、ruff 全绿。
- [x] 3.3 相关 e2e（快捷键/跳转行等）通过。
- [x] 3.4 `openspec-cn validate fix-input-shortcut-guards --strict` 通过并归档。
