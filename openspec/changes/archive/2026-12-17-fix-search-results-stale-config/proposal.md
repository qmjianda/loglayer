# Proposal

## Why

`SearchResultsPanel` 仅在 `fileId`/`query` 变化时清空并重载结果；同一查询下修改搜索配置（regex/caseSensitive/wholeWord/mode）或过滤导致匹配总数变化时：

- 已加载页的行保留旧 rank 内容/高亮与 hidden 状态；
- 若新 `matchCount < loadedCount`，`loadMore` 因 `offset >= matchCount` 直接返回，不重新加载；
- 界面显示 `50 / 3` 之类非法计数，点击结果可能跳到错误行。

## What Changes

- 搜索配置语义字段变化时重置 results/loadedCount/seq 并重新加载第一页。
- `matchCount` 减少到小于已加载数量时重置并重新加载；matchCount 增大保持已有页并按需加载更多。
- 补组件测试覆盖配置变化 + matchCount 缩小场景。

## Capabilities

### Modified Capabilities

- `search-results-ux` / `search-results-preview`：补充搜索条件变化时结果列表重置契约。

## Impact

- 前端：`frontend/src/components/SearchResultsPanel.tsx`、`SearchResultsPanel.test.tsx`。
