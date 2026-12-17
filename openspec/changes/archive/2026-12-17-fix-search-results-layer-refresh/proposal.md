# Proposal

## Why

搜索匹配集合的后端语义是物理行匹配，过滤/变换层变化时 `search_matches`（matchCount）通常保持不变，但 `visible_indices` 与可见行内容会变化。`SearchResultsPanel` 只在 `fileId`/`query`/搜索配置/matchCount 收缩时重置分页，导致过滤层变化后结果列表仍显示旧的 `hidden` 标记与行内容：被当前过滤层隐藏的匹配仍可点击，点击可能跳转到错误/不可见位置；变换层修改后的预览内容也过期。

## What Changes

- 复用 App 现有后端处理结果版本号 `bridgedUpdateTrigger`（`fileLoaded`/`pipelineFinished` 后递增）经 `SidebarView` 透传至 `SearchResultsPanel`；变化时重置分页并重新加载当前页，以刷新 `hidden`/`visualIndex`/内容。
- 补组件回归测试覆盖 pipeline revision 变化时 hidden 状态刷新。

## Capabilities

### Modified Capabilities

- `search-results-ux`：补充管线结果变化后搜索结果列表刷新契约。

## Impact

- 前端：`frontend/src/App.tsx`、`frontend/src/components/layout/SidebarView.tsx`、`frontend/src/components/SearchResultsPanel.tsx` 及测试。
