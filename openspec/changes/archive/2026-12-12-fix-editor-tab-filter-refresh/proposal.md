# Proposal

## Why

编辑器存在三个影响日常使用的回归：

1. 添加/移除过滤图层时，编辑器上方的过滤汇总条按条件挂载/卸载，导致标签栏和日志视图整体纵向跳动。
2. dockview 默认样式只在激活标签或 hover 时显示关闭按钮；多标签场景下非激活标签的 X 不可见，用户难以直接关闭目标标签。
3. 大文件过滤时，过滤前的在途 `read_processed_lines` 请求可能晚于过滤后的新请求返回，并把旧的未过滤行覆盖到前端缓存，表现为“过滤已完成但页面偶发不刷新”，直到再次滚动才恢复。

第 3 点已通过浏览器复现：过滤后总行数已变为 125,000，但首屏仍显示过滤前的 INFO 行；释放旧请求后滚动才显示 ERROR 行。根因是前端只按文件/监视版本校验响应，没有把管线数据版本纳入校验。

## What Changes

- 过滤汇总条改为固定高度：有活动文件时始终占位，无过滤条件时显示空态；新增/移除 chip 不再改变编辑器布局高度。
- 自定义标签的关闭按钮始终可见（包括非激活标签），不依赖 hover 或激活状态。
- 为日志行拉取增加数据版本守卫：管线/文件数据变化时递增版本，异步响应只有在版本仍为最新时才允许写入缓存；过期响应直接丢弃。
- 补充单元测试、Playwright e2e 回归，并更新 `level-quick-filters`、`recent-and-tab-navigation`、`log-viewer-lazy-loading` 的行为规范。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- `level-quick-filters`: 过滤汇总条保持固定高度，无过滤条件时显示空态，避免布局位移。
- `recent-and-tab-navigation`: 多标签场景下每个标签（含非激活标签）都提供可见的关闭按钮。
- `log-viewer-lazy-loading`: 异步行拉取结果按数据版本收敛，过期响应不得覆盖最新管线结果。

## Impact

- 前端：`App.tsx`、`components/FilterBar.tsx`、`components/EditorArea.tsx`、`components/LogViewer.tsx`。
- 测试：`FilterBar.test.tsx`、新增 `LogViewer` 过期响应回归测试、`tests/e2e/test_analysis_workflow.py` 等。
- 无后端 API、数据格式或依赖变化。
