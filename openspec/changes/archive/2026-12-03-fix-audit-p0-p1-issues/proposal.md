# Proposal

## Why

真实 UI 审计确认了多项商业软件标准下的阻断问题：正则搜索静默失效、SQL 式自动转换破坏普通字面搜索、大文件实时监视每次追加触发全量 stats/搜索扫描、监视开启后导出不可用、搜索结果预览按首尾区间取整段、自动换行导致行重叠、per-tab 搜索切 tab 被串写。需要在不新增产品功能的前提下修复正确性、性能与状态隔离问题。

## What Changes

- 修复 in-file 正则搜索参数顺序，并在 rg 失败时上报错误而不是静默返回空结果。
- 移除对普通输入的隐式 SQL 转换，避免 `status = 500` 这类字面查询被改写。
- 搜索计数改为真实的 1 基当前匹配；搜索完成后能稳定定位首条匹配。
- SearchPanel 随 active tab 同步查询，不再用旧输入覆盖新 tab。
- 搜索结果改为后端批量页接口（一次返回 visual index + 预览内容 + 是否被过滤隐藏），移除逐行转换和首尾大区间读取。
- 大文件 watch 追加改增量：只分析新增行；级别统计增量合并；stats rg 输出流式读取。
- watch 模式下导出使用会话读接口，不再依赖已关闭的 mmap。
- 修复空文件/无可见行状态、工作区根名称尾斜杠、内部 `.loglayer` 显示。
- 工作区搜索支持取消与重复提交保护；分屏激活 group 时同步 active panel。
- 自动换行在可变行高虚拟滚动完成前禁用，避免行重叠（保留设置项但标注不可用）。
- **BREAKING**：隐式 SQL 式查询不再自动转换；包含 ` = ` / `AND` 等字面查询按原文搜索。

## Capabilities

### New Capabilities

- `search-query-correctness`: 正则与字面搜索的输入语义、结果计数、搜索后定位。
- `large-file-live-watch`: 大文件追加时的增量分析、增量统计与内存上限。
- `search-results-preview`: 搜索结果分页预览的批量取数与过滤可见性。

### Modified Capabilities

- `per-tab-search`: 切换标签时搜索输入与查询状态隔离。
- `export-visible-view`: 实时监视模式下的可见行导出。
- `log-viewer-rendering`: 空文件/无可见行状态与自动换行安全行为。
- `workspace-search`: 请求取消、重复提交保护与结果定位。
- `file-tree-navigation`: 工作区根名称与内部目录过滤。
- `dockview-split`: 分屏 group 激活时的面板状态同步。

## Impact

- Backend: `bridge/search_matching.py`、`bridge/workers.py`、`bridge/boundary_input`、`bridge/file_bridge.py`、`bridge/session.py`、`search_mixin.py`、`loglayer/export.py`、`main.py`。
- Frontend: `SearchPanel.tsx`、`SearchResultsPanel.tsx`、`useSearch.ts`、`App.tsx`、`LogViewer.tsx`、`LogRow.tsx`、`WorkspaceSearchPanel.tsx`、`EditorArea.tsx`、`utils/index.ts`、`bridge_client.ts`。
- Tests: 新增 search regex/literal、watch incremental、export watch、search results page、per-tab sync、workspace cancel、path normalization 等单测/集成测试。
