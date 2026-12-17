# Proposal

## Why

上一轮修复了嵌套文件夹启停递归级联，但删除外层文件夹仍只删除自身与直接子层（`App.tsx` 过滤 `l.groupId === id`）。嵌套子文件夹内的孙图层会变成 `groupId` 指向已删除父节点的孤儿：图层树不可见，但 `enabled` 仍为 true，后端继续参与过滤/渲染，造成“删了分组却还在过滤”的隐蔽 bug。

## What Changes

- 抽共享 `collectLayerSubtreeIds(layers, rootId)` 递归收集任意深度后代（Set 防环），供启停级联与删除级联共用。
- `useLayerManagement` 新增 `removeLayer(id)`：删除自身及全部后代；`App` 的文件夹/图层删除接入该方法（FilterBar 单层移除保持只删自身）。
- 删除选中文件夹/孙层后已有 selectedLayerId 清理 effect 自动回到空态。
- 补 hook 删除嵌套文件夹测试与工具单测。

## Capabilities

### Modified Capabilities

- `layer-interaction`：补充删除嵌套文件夹递归清理全部后代契约。

## Impact

- 前端：新增 `utils/layerTree.ts`，修改 `useLayerManagement.ts`、`App.tsx` 及测试。
- 无后端逻辑变更。
