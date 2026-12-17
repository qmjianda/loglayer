# Proposal

## Why

局部组件处理 Escape 后未隔离冒泡，事件仍到达 window 的全局 Escape 处理器（`useUIState`）：

- `BookmarkPopover` 书签注释输入框按 Escape 关闭浮层后，全局处理器继续收起查找条/清空搜索；
- `EditorGoToLineWidget` 跳转行输入框 Escape 同样冒泡，可能同时关闭查找条/清空搜索；
- `SearchPanel` 搜索框 Escape 清空本地输入后继续触发全局清空，存在重复处理；
- 全局 `useUIState` 未检查 `defaultPrevented`，任何已 preventDefault 的 Escape 仍会被二次执行。

## What Changes

- `BookmarkPopover`、`EditorGoToLineWidget`、`SearchPanel` 的 Escape 分支补 `stopPropagation()`（SearchPanel 同时 preventDefault）。
- `useUIState` 全局 keydown 入口在 `e.defaultPrevented` 时直接返回，统一让位给已消费事件。
- 补 4 个组件/hook 回归测试。

## Capabilities

### Modified Capabilities

- `app-shell-controls`：补充局部 Escape 消费隔离与全局快捷键 defaultPrevented 守卫契约。

## Impact

- 前端：`components/BookmarkPopover.tsx`、`EditorGoToLineWidget.tsx`、`SearchPanel.tsx`、`hooks/useUIState.ts` 及测试。
