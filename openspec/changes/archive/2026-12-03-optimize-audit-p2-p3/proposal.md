# Proposal

## Why

首轮 P0/P1 已归档。剩余问题主要是结果区空间利用、分屏监视提示重复、长行不可读，以及大目录/大结果集的渲染开销。继续做不改变功能边界的体验与性能优化。

## What Changes

- 搜索已有结果时隐藏“搜索技巧”区，把侧栏空间让给结果列表；清空搜索后恢复。
- 搜索结果行提供完整内容 tooltip，长行不必进入日志视图即可确认。
- 分屏/多面板下“新增 N 行”监视浮层只在当前激活面板显示，避免同一文件重复浮层覆盖正文。
- 工作区搜索结果行与文件树行启用 `content-visibility: auto`，降低大列表离屏渲染开销。
- 允许 `Ctrl/Cmd+Shift+P`、`F1` 等命令面板快捷键在输入框聚焦时生效（普通字符输入仍不受影响）。

## Capabilities

### New Capabilities

- `search-results-ux`: 结果区空间与长行可读性。
- `watch-indicator-active-pane`: 监视提示按激活面板显示。

### Modified Capabilities

- `workspace-search`: 大结果集的离屏渲染优化。
- `file-tree-navigation`: 大目录的离屏渲染优化。
- `shortcut-discovery`: 命令面板快捷键在输入框聚焦时的作用域。

## Impact

- Frontend: `SearchPanel.tsx`、`SearchResultsPanel.tsx`、`LogViewer.tsx`、`EditorArea.tsx`、`WorkspaceSearchPanel.tsx`、`FileTree.tsx`、`useCommands.ts`。
- Tests: SearchPanel、SearchResultsPanel、LogViewer watch indicator、useCommands。
