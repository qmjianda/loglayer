# Design

## Context

`InspectorPanel` 内多处折叠头共用向右箭头 SVG，通过旋转实现展开/折叠；`UnifiedPanel` 使用 `collapsed ? '' : 'rotate-90'`，而 `InspectorPanel` 误写成 `expanded ? '' : 'rotate-90'`。同时 `InspectorPanel` 根节点 `onKeyDown` 对所有冒泡的 Escape 都调用 `setSelectedLayerId(null)`，子控件内的编辑态 Escape 没有隔离。

## Decisions

- 箭头：统一按“展开=旋转 90°（向下）、折叠=不旋转（向右）”实现，两个位置（通用 SectionHeader 与书签头）同步修正。
- Escape：子控件在自己的 Escape 分支中 `preventDefault()` + `stopPropagation()`；根节点处理器额外忽略 `e.defaultPrevented` 与来自输入控件/contenteditable 的事件，避免以后新增输入控件再次触发。
- 测试：在 `InspectorPanel.test.tsx` 增加集成回归（箭头 class、重命名 Escape、预设浮层 Escape、配置区普通 Escape），`LayersPanel.test.tsx` 保留重命名 Escape 取消编辑的既有断言。

## Non-Goals

- 不改变图层选中/取消选中的其他入口（关闭按钮、点击列表空白）。
- 不调整折叠区默认展开状态与高度。
