# Design

## Context

`useBookmarkLogic` 在 window 上监听 F2 并直接 `preventDefault`/调用后端；App 实际使用它进行书签导航，而 `useUIState` 中的 F2 回调路径未接线。因此 PR #63 的输入态测试未覆盖真实调用链。

## Decisions

- 抽出 `isEditableEventTarget(target)` 统一判断 INPUT/TEXTAREA/SELECT/isContentEditable/`closest(...)`。
- `useBookmarkLogic` 在 `e.defaultPrevented || isEditableEventTarget(e.target)` 时直接 return（不 preventDefault），保证图层行 F2 重命名等先处理者不被重复触发。
- `useUIState` 与 `useCommands` 复用共享判断，行为对 select 元素也保持一致让位；保留 Ctrl+F/F1/Mod+Shift+P 等既有例外。
- 不改变正常区域 F2 导航与方向语义。

## Risks

- 低风险：仅在输入/已消费事件场景阻止全局书签导航；正常 F2 快捷方式行为不变。
