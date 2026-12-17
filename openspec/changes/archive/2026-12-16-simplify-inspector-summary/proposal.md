# Proposal

## Why

右侧检视台的顶部属性区同时承担“文件摘要”和“图层配置”两种内容，带来三个问题：

1. 点击图层打开配置后，再次点击同一图层会取消选中并切换回文件摘要，看起来像“点击图层触发了文件信息卡”，交互反直觉。
2. 文件摘要中的级别分布（FATAL~TRACE 堆叠条与计数）与图层系统、FilterBar 重复；点击摘要中的级别会隐式创建/改写固定 id 的 `quick-level-filter` 图层，语义混乱。
3. 文件加载完成即无条件请求 `/api/log_level_stats`，后端对整文件启动一次 ripgrep 扫描（大文件首次打开成本高），而用户未必需要该统计；文件大小/行数在状态栏已有显示。

## What Changes

- 移除文件摘要中的级别分布堆叠条、级别计数、统计加载骨架及“点击级别快速过滤”按钮；文件信息降级为配置区上方一行紧凑文件栏（文件名 + 完整路径 + 复制按钮）。
- 属性区专用于图层配置：未选中图层时显示空态提示，不再显示文件摘要；保留已有固定高度、拖拽/键盘调整、双击复位与高度持久化行为（`improve-json-filter-ux`）。
- 再次点击已选中图层不再取消选中；取消选中仅通过配置区关闭按钮、Escape 或点击图层列表空白区域。
- 打开/加载/切文件时不再自动请求 `/api/log_level_stats`；移除 `useLogLevelStats` 前端链路与 `toggleQuickLevel`。
- 保留 FilterBar 对历史 `quick-level-filter` 图层的标签展示与移除能力；后端 `/api/log_level_stats` 与 `LevelStatsService` 本变更不动。
- 更新受影响的测试与 e2e。

## Capabilities

### Modified Capabilities

- `right-inspector-panel`：文件摘要缩减为紧凑文件栏；未选中图层显示空态。
- `layer-interaction`：图层选中不再通过再次点击取消。
- `level-quick-filters`：移除摘要级别统计点击过滤入口。
- `stats-follow-active-file`：移除文件打开/切换时自动拉取级别统计。
- `log-level-stats`：移除前端统计请求竞态约束（前端不再自动请求）。
- `loading-skeletons`：移除统计加载骨架。

## Impact

- 前端：`InspectorSummary`（替换为紧凑文件栏）、`InspectorPanel`、`LayersPanel`、`App`、`InspectorDock`、`levelFilter`、删除 `useLogLevelStats`。
- 测试：前端 vitest（InspectorPanel/InspectorSummary/LayersPanel/InspectorDock/levelFilter/useLogLevelStats）、e2e 分析工作流中依赖摘要级别按钮的用例。
- 后端：不修改。
- 存储：不新增 key。
