# Proposal

## Why

`RemotePathPicker` 底部提示写明 “Esc 取消”，但组件仅监听 Ctrl+R 刷新，没有 Escape 关闭处理；按下 Esc 时选择器不关闭，事件还会冒泡到全局 `useUIState` 快捷键（可能同时收起查找条/清空搜索）。此外选择器容器缺少模态对话框语义（`role="dialog"` / `aria-modal` / 标题）。

## What Changes

- 在 `RemotePathPicker` 打开时的键盘监听（捕获阶段）处理 Escape：`preventDefault`、`stopPropagation` 并调用 `onOpenChange(false)`。
- 容器补充 `role="dialog"`、`aria-modal="true"`、`aria-label={title}`。
- 补组件测试：Esc 关闭且阻止全局监听、对话框语义。

## Capabilities

### Modified Capabilities

- `remote-picker-keyboard`（新增）：远程路径选择器键盘取消与模态可访问性契约。

## Impact

- 前端：`frontend/src/components/RemotePathPicker.tsx`、`RemotePathPicker.test.tsx`。
