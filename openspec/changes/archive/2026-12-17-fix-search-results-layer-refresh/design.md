# Design

## Context

`SearchResultsPanel` 的 reset effect 依赖 `[fileId, query, searchConfigKey]`，matchCount 收缩 effect 只覆盖匹配集合变化；图层过滤/变换变化后 matchCount 可能不变但可见行集变化，后端 `get_search_results_page` 返回的 `hidden`/`visualIndex`/`content` 已过期。

## Decisions

- 复用 `useFileManagement` 的 `bridgedUpdateTrigger`（`fileLoaded` 与 `pipelineFinished` 都会 `triggerUpdate()` 递增）作为 `SidebarView` 的 `pipelineRevision` prop，避免新增 App 状态与额外管线逻辑。
- `SidebarView` 新增可选 `pipelineRevision` prop（默认 0），透传给 `SearchResultsPanel`。
- `SearchResultsPanel` 的 `resetPagination` 触发 effect 与自动首屏加载 effect 依赖加入 `pipelineRevision`。
- 搜索本身触发的 pipelineFinished 也会刷新结果，保证 hidden/内容与当前过滤层一致；代价是一次结果页重载，可接受。
- 不改变分页大小与后端接口；不引入新依赖。

## Risks

- pipelineFinished 频繁（watch 追加）时结果列表会重载回第一页；这是保证结果正确性的必要代价，后续可做保留 offset 的增量刷新，但当前以正确性优先。
