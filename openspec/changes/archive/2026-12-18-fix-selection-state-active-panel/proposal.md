# Proposal

## Why

`LogViewer` 的原生选择监听 useEffect 不区分面板是否激活：所有已挂载（包括隐藏/失活）的日志面板都会监听全局 `selectionchange`/`mouseup` 并共享写入 App 的 `canvasSelectedText`；并且面板失活或卸载时不会清空该状态。

结果：在文件/面板 A 选中文本后切换到 B（或关闭面板），状态栏“已选 X 行 · Y 字符”仍显示旧选择，Ctrl+F 也会用旧选择预填查找词；多个挂载面板同时重复上报相同选择。

## What Changes

- 选择监听仅在 `isActive` 时注册；失活或激活面板卸载时调用 `onSelectedTextChange('')` 清空共享选择状态；非激活面板卸载不干扰当前激活面板选择。
- 新增 `LogViewer.selection.test.tsx` 2 例：失活清空并移除监听、激活面板卸载清空。
- 同步 OpenSpec `selection-state-isolation`。

## Capabilities

### Modified Capabilities

- `selection-state-isolation`（新增）：选中文本状态按激活面板隔离与失活/卸载清空契约。

## Impact

- 前端：`frontend/src/components/LogViewer.tsx`、新增 `LogViewer.selection.test.tsx`。
