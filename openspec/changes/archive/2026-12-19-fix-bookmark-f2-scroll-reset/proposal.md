# Proposal

## Why

`useBookmarkLogic` 的 F2 书签导航在设置 `scrollToIndex = targetIdx` 后安排 150ms 定时器将其清空，用于允许再次跳转同一目标。但该 hook 的主 effect 依赖 `highlightedIndex`，导航成功时同时调用 `setHighlightedIndex(targetIdx)` 会触发列表重建 → effect cleanup 执行并 `clearTimeout(scrollTimeoutRef.current)`，刚设置的 150ms 定时器立即被取消，`scrollToIndex` 永久停留在目标值。

结果：F2 跳到一个书签后用户手动滚开，再次按 F2（尤其单书签 next/prev 回到同一行）因 `scrollToIndex` 值未变，LogViewer 定位 effect 不再触发，无法再次滚动到该书签。先红测试复现：F2 选中 5 后等待 600ms，`scrollToIndex` 仍为 5 而未清空。

## What Changes

- 将 `scrollTimeoutRef` 的清理移到独立只依赖 `[]` 的卸载 cleanup effect；F2 监听 effect 的 cleanup 仅保持 `cancelled=true` 与移除 keydown 监听，不再清除 150ms 滚动重置定时器。
- 保留同一 F2 处理器内“先清旧定时器再设新定时器”的快速连续导航防抖语义。
- 新增 `useBookmarkLogic.test.ts` 状态化 hook 回归用例：高亮更新后 150ms 仍清空 `scrollToIndex`。

## Capabilities

### Modified Capabilities

- `jump-navigation`：F2 书签导航的滚动信号在 highlight 更新后仍按 150ms 复位，允许重复跳转同一书签。

## Impact

- 前端：`frontend/src/hooks/useBookmarkLogic.ts`、`frontend/src/hooks/useBookmarkLogic.test.ts`；不改变 F2 快捷键守卫/乱序丢弃/文件隔离语义。
