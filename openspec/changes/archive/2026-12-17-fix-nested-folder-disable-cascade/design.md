# Design

## Context

`isLayerEffectivelyEnabled` 已在 `frontend/src/utils/layerEnabled.ts` 实现祖先链检查，用于渲染计划；但文件夹启停写入逻辑 `toggleLayer` 只改直接子层，后端层实例构建仅看 `l_conf.get("enabled")`，FilterBar 只用 `isFilteringLayer`（单层 enabled），多层嵌套时出现“UI 局部禁用但后端仍生效/过滤条仍显示”的不一致。

## Decisions

- 前端 `toggleLayer`：以 BFS/闭包从目标 id 收集所有 groupId 指向已收集集合的层（Set 防环），统一设置 `enabled = !target.enabled`。
- `LayersPanel`：接入公共 `buildLayersById` + `isLayerEffectivelyEnabled` 计算 `effectivelyDisabled`（与渲染计划一致）。
- 后端新增 `layer_state.py`：
  - `is_layer_effectively_enabled(layer, by_id)`：自身 enabled 且沿 groupId 祖先链全部 enabled；缺失父节点按孤儿视为自身状态；成环返回 False。
  - `effectively_enabled_layer_configs(layers)`：过滤出有效层。
  - 接入 `_sync_layers`、`sync_decorations`、`_start_pipeline` stats 判定、`_refresh_watched_file` analysis_layers 构建。
- FilterBar：`layers.filter(layer => isFilteringLayer(layer, registry) && isLayerEffectivelyEnabled(layer, byId))`。

## Non-Goals

- 不改变单层启用/禁用的既有行为与缓存键格式（`compute_layers_hash` 已包含文件夹 enabled 字段，父文件夹切换会改变 hash）。
- 不改动系统托管书签层逻辑。
