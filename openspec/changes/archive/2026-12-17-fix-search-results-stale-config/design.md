# Design

## Context

`SearchResultsPanel` 的 reset effect 依赖 `[fileId, query]`；`loadMore` 依赖 `[fileId, query, matchCount]` 并用 `loadedCountRef.current` 作为 offset。因此配置变化（matchCount 不变）完全不刷新；matchCount 变小时 loadMore 早退。

## Decisions

- 计算 `searchConfigKey = JSON.stringify([searchConfig?.regex ?? false, searchConfig?.caseSensitive ?? false, searchConfig?.wholeWord ?? false, searchConfig?.mode ?? 'highlight'])`。
- reset effect 依赖 `[fileId, query, searchConfigKey]`：递增 seq、清零 loadedCount/loading/results/error。
- 增加 matchCount 收缩 effect：若 `matchCount < loadedCountRef.current` 则执行同样的 reset（matchCount 增大不清空，避免 watch 追加导致闪烁）。
- loadMore 仍按 `offset < matchCount` 守卫；reset 后 effect 自动加载第一页。
- 测试使用 rerender 模拟同 query 切换 regex 且 matchCount 500→1，断言重新请求 offset 0 并展示 `1 / 1` 与新内容。

## Non-Goals

- 不改变分页大小/后端 page 接口。
- 不引入 layer revision prop（过滤层改变且 matchCount 不变时的 hidden 刷新留待后续）。
