# Proposal

## Why

`RemotePathPicker` 作为模态路径选择器（PR #81 已补 `role="dialog"` / `aria-modal` 与 Escape 关闭），但关闭或卸载后焦点丢失到 `document.body`，键盘/读屏用户无法回到“浏览并打开”等触发控件；同时组件内 `autoFocus` 输入框会在打开提交阶段夺走焦点，因此需在打开渲染瞬间记录原焦点。

## What Changes

- 打开时记录 `document.activeElement`（渲染阶段基于 `open` 边沿捕获，避免被 `Command.Input autoFocus` 覆盖）；取消/关闭/卸载时调用 `focus()` 还回触发元素；成功选择文件或文件夹后不强制回焦，让焦点留给新打开的内容。
- 新增回归测试：关闭后焦点回到触发按钮；再次打开后卸载也恢复焦点。
- 同步 OpenSpec `remote-picker-keyboard`。

## Capabilities

### Modified Capabilities

- `remote-picker-keyboard`：补充模态选择器关闭后的焦点返回契约。

## Impact

- 前端：`frontend/src/components/RemotePathPicker.tsx`、`RemotePathPicker.test.tsx`。
