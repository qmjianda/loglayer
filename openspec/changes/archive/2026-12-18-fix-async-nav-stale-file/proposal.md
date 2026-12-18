# Proposal

## Why

书签相关的两处异步导航在等待后端响应期间未校验当前文件是否已切换：

- `useBookmarkLogic` F2/Shift+F2 等待 `getNearestBookmarkIndex(activeFileId, ...)` 返回后直接 `setScrollToIndex/setHighlightedIndex`；若等待期间用户切换文件或卸载，结果会应用到新文件错误行（或已卸载组件）。
- `useBookmarks.jumpTo` 等待 `physicalToVisualIndex(fileId, lineIndex)` 后直接调用 `onJump`，同样会把旧文件行号滚动应用到新文件。

## What Changes

- `useBookmarkLogic` effect 内增加取消标记（cleanup 置 true，涵盖文件切换/依赖重建/卸载），await 后若已取消或索引非法则丢弃。
- `useBookmarks.jumpTo` 捕获请求文件 id，await 后校验 `fileIdRef.current` 仍为同一文件，否则丢弃。
- 补 2 个 deferred 竞态回归测试，同步 OpenSpec `async-navigation-isolation`。

## Capabilities

### Modified Capabilities

- `async-navigation-isolation`（新增）：异步书签导航响应在文件切换后的丢弃契约。

## Impact

- 前端：`frontend/src/hooks/useBookmarkLogic.ts`、`frontend/src/hooks/useBookmarks.ts` 及对应测试。
