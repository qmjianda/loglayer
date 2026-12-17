# Design

## Context

`InspectorPanel` 顶部属性区按 `selectedLayer` 在 `InspectorSummary` 与 `DynamicForm` 之间切换；`LayersPanel` 再次点击已选图层会 `onSelect(null)`，从而把属性区切回文件摘要。`InspectorSummary` 展示级别堆叠条/计数，点击时经 `toggleQuickLevel` 隐式创建或改写 `quick-level-filter` 图层。`App` 在文件加载完成时无条件调用 `useLogLevelStats`，触发后端整文件 rg 扫描。`improve-json-filter-ux` 已为属性区加入固定高度、拖拽/键盘调整、双击复位与 `inspectorConfigHeight` 持久化，本变更必须保留这些行为。

## Goals / Non-Goals

**Goals:**

- 属性区只承担图层配置（或空态），彻底移除“两用”切换。
- 移除级别统计 UI 与自动拉取，消除全文件 rg 扫描与隐式图层改写。
- 保留路径复制能力与配置区高度稳定性。
- 图层选中语义明确：再次点击不取消选中。

**Non-Goals:**

- 不删除后端 `/api/log_level_stats`、`LevelStatsService` 及其后端测试（后续单独评估）。
- 不改变 FilterBar 对已有过滤图层的展示与移除；历史 `quick-level-filter` 图层仍可显示与移除。
- 不改变 `improve-json-filter-ux` 的 JSON Lines 警告、动态表单布局与高度持久化语义。

## Decisions

### 1. 紧凑文件栏替代文件摘要

新建 `InspectorFileHeader`：单行显示文件名、截断的完整路径与复制按钮（沿用 `copyTextWithFeedback` 反馈）；不显示大小、行数、级别分布与骨架。大小/行数继续由底部状态栏显示。文件栏位于配置区上方，不占用可调整的配置区高度。删除 `InspectorSummary.tsx` 及其测试，由 `InspectorFileHeader.tsx` 及测试取代。

### 2. 属性区固定为图层配置/空态

`InspectorPanel` 保留 `data-testid="inspector-config-pane"`、固定高度 `configHeight`、分隔条与 `inspectorConfigHeight` 持久化；仅将未选中分支由 `InspectorSummary` 替换为空态提示（`data-testid="inspector-config-empty"`）。移除 `logLevelStats`、`activeLevels`、`onToggleLevel`、`statsLoading` props 及 `InspectorDock` 透传。

### 3. 取消选中的明确入口

`LayersPanel` 头部点击与 Enter/Space：未选中→选中；已选中→保持选中（不调用 `onSelect(null)`）。取消选中通过配置区关闭按钮、`InspectorPanel` 根节点上的 Escape 键处理，以及点击图层列表空白区域。折叠切换仍仅通过文件夹箭头按钮。

### 4. 停止前端级别统计自动拉取

删除 `useLogLevelStats` 及其测试；`App` 移除打开/加载/切文件时的 `refreshLogLevelStats` 调用、`activeLevels`、`handleToggleLevel` 及向 `InspectorDock` 的传递。`levelFilter.ts` 移除 `toggleQuickLevel`（及其测试），保留 `getQuickLevels`、`isQuickLevelLayer`、`QUICK_LEVEL_LAYER_ID` 供 FilterBar 显示/移除历史图层。`LogLevelStats` 类型与 `bridge_client` 后端 API 暂时保留。

## Risks / Trade-offs

- 删除摘要后用户不能再一键按级别过滤；用户仍可通过“添加图层 → LEVEL 级别过滤”实现，FilterBar 统一展示生效条件。
- Escape 在 `InspectorPanel` 根节点处理，可能被子树内表单/菜单消费但不会影响焦点外的全局快捷键；仅在 `selectedLayerId` 存在时生效。
