# Proposal

## Why

- `useLayerManagement.toggleLayer` 仅切换文件夹自身与**直接子层** `enabled`；嵌套子文件夹下的孙图层仍保持 enabled。
- 后端 `_sync_layers`/`sync_decorations`/watch 刷新仅按单层 `enabled` 判断，不检查祖先文件夹，导致被禁用外层文件夹内的孙过滤/转换图层仍参与管线并对视图生效；前端 FilterBar 也会把这类层当作有效过滤条件展示。
- 与规格“关闭文件夹同步子层（后端不再过滤）”在多层嵌套场景不一致。

## What Changes

- 前端 `toggleLayer` 递归收集所有后代（任意深度）并级联 enabled；`LayersPanel` 使用共享 `isLayerEffectivelyEnabled` 判断视觉禁用态。
- 后端新增共享 `layer_state.is_layer_effectively_enabled`，在 sync_layers / sync_decorations / 管线 stats 触发 / watch 刷新构建层实例时忽略祖先被禁用的图层（防御旧数据/脏数据）。
- FilterBar 仅展示有效启用（祖先均启用）的过滤层。
- 补前端 hook/FilterBar 与后端嵌套文件夹启停回归测试。

## Capabilities

### Modified Capabilities

- `layer-interaction`：补充嵌套文件夹启停递归级联契约。

## Impact

- 前端：`useLayerManagement.ts`、`LayersPanel.tsx`、`FilterBar.tsx` 及测试。
- 后端：新增 `layer_state.py`，接入 `file_bridge.py`；新增单测。
