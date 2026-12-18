# Design

## Context

`frontend/src/constants/shortcuts.ts` 注册 `search.case/wholeWord/regex` 为 Alt+C/W/R，“查找框内切换”，两个查找输入组件按钮 title 也这样展示。`SearchPanel` 实现了 Alt 处理，而 `EditorFindWidget` 遗漏；且两者都未阻止默认事件。

## Decisions

- `EditorFindWidget.handleKeyDown` 在 Enter/Escape 前处理 `e.altKey`，按 `e.code`（KeyC/KeyW/KeyR）优先、`e.key.toLowerCase()` 兜底匹配，命中后 `preventDefault` 并调用 `onConfigChange` updater。
- `SearchPanel` 在 `if (e.altKey)` 分支顶部添加 `e.preventDefault()`，不改变原有 code/key 判断与 setConfig 逻辑。
- 不引入全局 Alt 监听，避免与输入态/其他组件冲突；Alt+W 关闭面板由 useCommands 仅在非输入态处理，输入态优先查找选项。

## Risks

- 低风险：仅在查找输入框聚焦且按下 Alt+C/W/R 时切换既有配置项并阻止默认输入；其他 Alt 组合不拦截。
