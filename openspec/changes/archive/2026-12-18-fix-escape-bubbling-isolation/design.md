# Design

## Context

React 合成事件在根容器执行后仍会向 document/window 冒泡；全局 Escape 在 window 监听。PR #55/#68 已为 InspectorPanel/SavePresetPopover/EditorFindWidget 做过隔离，但 BookmarkPopover、EditorGoToLineWidget、SearchPanel 仍遗漏；全局 hook 也未检查 `defaultPrevented`。

## Decisions

- 局部输入组件 Escape 统一 `preventDefault + stopPropagation + onClose/清空`，确保只执行本地语义。
- `useUIState` 的 handleKeyDown 顶部检查 `e.defaultPrevented` 直接 return，作为所有局部/第三方处理器消费事件后的防线。
- 不改变非输入态全局 Escape 两段式（收起 find → 清空搜索）；不改变 Escape 关闭模态/菜单的既有捕获逻辑。

## Risks

- 低风险：仅在局部已处理/已 preventDefault 的事件上阻止全局处理；正常全局 Escape 行为不变。
