# Design

## Context

`useLayerManagement` 以 `useState(null)` 管理 `selectedLayerId`，只由 UI 显式更新；`activeFileId` 变化与 `layers` 变更均未同步。`InspectorPanel` 把 JSON 字段/候选点击直接转给 `onAddLayer`，而 `addLayer` 无条件 push。

## Decisions

- 选中清理：
  - `useEffect(() => setSelectedLayerId(null), [activeFileId])`，确保跨文件不复用旧选中 id（即使新文件存在同 id 图层也不会误选）。
  - `useEffect(() => { if (selectedLayerId && !layers.some(l => l.id === selectedLayerId)) setSelectedLayerId(null); }, [layers, selectedLayerId])`，覆盖删除图层/删除分组/撤销重做/恢复后丢失的情况。
- JSON 字段去重放在 `InspectorPanel`：
  - 定义 `jsonConditionKey(type, config)`：对 JSON_FIELD / JSON_FIELD_HIGHLIGHT 归一化 `{type, field(trim), operator(default equals), value(operator=exists 时忽略), ignoreCase}`。
  - `handleAddJsonLayer(type, config)`：在 `layers` 中找同 key 的现有层；找到则选中它，若禁用则 `onLayerUpdate(id, { enabled: true })`，若其父分组禁用也一并启用；未找到则调用 `onAddLayer`。
  - 不改通用 `addLayer`，避免影响用户故意创建多个其它类型图层的自由度。

## Non-Goals

- 不清理历史已经存在的重复图层（用户可手动删除）。
- 不改变 JSON 字段/候选值的筛选语义与后端采样。
