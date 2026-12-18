# Proposal

## Why

`useSearch` 的搜索导航（F3/Shift+F3 的 `findNextSearchMatch`、结果列表跳转的 `jumpToRank`）在等待后端 `getNearestSearchRank`/`getSearchMatchIndex` 期间未校验文件/面板是否已切换：

- 迟到的旧请求仍会写入旧面板的 `currentMatchRank` 并返回旧文件行索引，调用方（App/SidebarView）随后用该索引滚动当前新文件，造成跨文件误跳转；
- 与 PR #83 修复的书签异步导航属同一类竞态。

## What Changes

- `useSearch` 维护 `activeFileIdRef`/`activePanelIdRef` 最新引用；`findNextSearchMatch` 与 `jumpToRank` 在发起请求前捕获 file/panel，id 每次 await 返回后校验，已切换则返回 -1 且不更新面板 rank。
- 新增 2 个 deferred 延迟响应回归测试（F3 导航、rank 跳转等待期间切换文件/面板）。
- 同步 OpenSpec `async-navigation-isolation` 规范。

## Capabilities

### Modified Capabilities

- `async-navigation-isolation`：补充搜索导航异步响应按文件/面板隔离契约。

## Impact

- 前端：`frontend/src/hooks/useSearch.ts`、`useSearch.test.ts`。
