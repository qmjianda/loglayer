# Proposal

## Why

`useUIState` 全局快捷键中 Ctrl/Cmd+Z、Ctrl/Cmd+Y、Ctrl/Cmd+G、F2 没有 `!isInput` 守卫（同文件 Ctrl+B/O/H 已有守卫）：

- 在搜索框、图层配置输入框等文本控件内按 Ctrl+Z / Ctrl+Y，本应撤销/重做文本，却被全局 `preventDefault` 并触发图层撤销/重做。
- 在输入框内按 Ctrl+G 会打开跳转行浮层并抢焦点；按 F2 触发书签导航。

## What Changes

- 为 Ctrl/Cmd+Z、Ctrl/Cmd+Y、Ctrl/Cmd+G、F2 增加 `!isInput` 守卫；保留 Ctrl+F 明确要求的输入框内可用语义与 Escape 两段式行为。
- 补 `useUIState.test.ts` 回归：输入框内 Ctrl+Z/Y/G/F2 不触发全局动作；非输入态行为保持不变。

## Capabilities

### Modified Capabilities

- `app-shell-controls`：补充输入态全局快捷键让位契约。

## Impact

- 前端：`frontend/src/hooks/useUIState.ts`、`frontend/src/hooks/useUIState.test.ts`。
- 无后端/存储/依赖变更。
