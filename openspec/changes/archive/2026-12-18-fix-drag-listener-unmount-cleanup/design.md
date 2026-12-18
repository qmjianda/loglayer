# Design

## Context

四处拖拽代码复制粘贴相同模式：`addEventListener('mousemove'/'mouseup')`，仅依赖 mouseup 移除监听，没有组件卸载清理。组件卸载时闭包引用仍挂在全局目标上。

## Decisions

- 新增 `useGlobalDrag` hook：`startDrag(target, onMove, onEnd?)` 记录当前会话的 cleanup；`handleUp` 先清理再回调 `onEnd`；新的 `startDrag` 先清理旧会话；`useEffect` 返回 `endDrag` 在卸载时清理。
- target 支持 `Document | Window`，4 处按原语义保留（3 个 document、查找条 window）。
- 不改拖拽交互/夹取逻辑；保留 `onEnd` 回调语义（InspectorPanel 在 mouseup 提交高度持久化、EditorFindWidget 复位 `isResizing`）。
- 测试验证 hook 行为（move/up/卸载/重复 start）与 4 个组件拖拽中卸载调用 `removeEventListener`。

## Risks

- 低风险：仅监听生命周期收敛；正常拖拽行为与现有测试一致。
