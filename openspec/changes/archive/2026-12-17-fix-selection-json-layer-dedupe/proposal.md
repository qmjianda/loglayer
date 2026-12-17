# Proposal

## Why

- `useLayerManagement` 的 `selectedLayerId` 只在初始化为 null，切文件时不清空；删除当前选中图层（包括删除分组连带子层）或撤销/重做后图层消失时也不清理。切到另一个文件时右侧配置区显示空态但内部仍保留旧 id；若新文件存在同 id 图层可能错误高亮/编辑。
- `InspectorJsonFields` 的字段/候选值按钮每次点击都调用 `addLayer`，重复点击同一字段或候选值会堆叠多个同配置 JSON 字段过滤/高亮图层，用户难以分辨且影响性能。

## What Changes

- `useLayerManagement`：`activeFileId` 变化时清空 `selectedLayerId`；当前 `layers` 不再包含选中 id（删除/撤销/重做/恢复）时自动清空，避免悬空选中。
- `InspectorPanel` 的 JSON 字段入口统一走去重逻辑：已存在等价 JSON 字段过滤/高亮图层时选中已有图层（如被禁用则启用自身及父分组），不再新增重复层；不存在时保持原 `onAddLayer` 行为。
- 补 hook/组件回归测试覆盖切文件清空（含同 id 碰撞）、删除/恢复丢失清空、重复点击去重、禁用层启用、不同字段仍新建。

## Capabilities

### Modified Capabilities

- `layer-interaction`：补充选中状态清理与 JSON 字段入口去重契约。

## Impact

- 前端：`useLayerManagement.ts`、`InspectorPanel.tsx` 及对应测试。
- 无后端/存储/依赖变更。
