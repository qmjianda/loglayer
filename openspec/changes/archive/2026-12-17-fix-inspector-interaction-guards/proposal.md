# Proposal

## Why

- `InspectorPanel` 的折叠标题箭头条件写反：展开时仍显示向右箭头（像折叠），折叠时显示向下箭头（像展开），图层区与书签区均受影响。
- `InspectorPanel` 根节点的 Escape 监听会捕获子树冒泡事件：在图层重命名输入框或“保存为预设”输入框中按 Escape，原本只应取消编辑，却同时把当前选中图层取消，配置区被关闭。

## What Changes

- 修正 `InspectorPanel` 图层/书签折叠头箭头旋转条件，展开时箭头向下、折叠时向右。
- 收紧 Escape 处理作用域：输入控件（input/textarea/select/contenteditable）内的 Escape 不触发取消选中；重命名输入框与保存预设浮层的 Escape 显式 `preventDefault` + `stopPropagation`。
- 补组件测试覆盖箭头方向、重命名/预设 Escape 不取消选中、普通配置区 Escape 仍取消选中。

## Capabilities

### Modified Capabilities

- `right-inspector-panel`：补充折叠标题反馈与 Escape 作用域要求。
- `layer-interaction`：补充编辑输入态 Escape 仅退出当前编辑。

## Impact

- 前端：`InspectorPanel.tsx`、`LayersPanel.tsx`、`inspector/SavePresetPopover.tsx` 及对应测试。
- 无后端、存储、依赖变更。
