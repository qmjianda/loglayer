# Design

## Context

`App.tsx` 的 `onLayerRemove` 仅 `prev.filter(l => l.id !== id && l.groupId !== id)`；嵌套文件夹外层删除后孙层残留孤儿。`toggleLayer` 已在上一轮实现 BFS 收集后代，可复用同一逻辑。

## Decisions

- 新增 `frontend/src/utils/layerTree.ts`：`collectLayerSubtreeIds(layers, rootId)` 使用 Set + 循环扩展收集任意深度后代，天然避免 groupId 成环死循环。
- `useLayerManagement.toggleLayer` 复用该工具；新增 `removeLayer(id)`：`updateLayers(prev => prev.filter(l => !ids.has(l.id)))`，并在返回对象暴露。
- `App.tsx` destructure `removeLayer`，`InspectorDock` 的 `onLayerRemove={removeLayer}`；FilterBar 的 `handleRemoveFilterLayer` 保持单层移除语义（过滤条 chip 仅移除该过滤层）。
- 测试：工具单测（嵌套/成环/未知 id）；hook 测试删除外层文件夹移除所有后代而保留顶层其它层；仅删除孙层不影响父文件夹。

## Non-Goals

- 不改 FilterBar 单层移除语义（过滤条不展示文件夹）。
- 不改后端同步接口；后端祖先链有效启用判断已在上一轮提供兜底。
