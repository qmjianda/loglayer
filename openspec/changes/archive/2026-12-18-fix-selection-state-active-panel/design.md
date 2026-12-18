# Design

## Context

`canvasSelectedText` 在 App 中全局共享，状态栏选择统计和 Ctrl+F 预填都读它。LogViewer 选择 effect 原先无条件监听 document/window，且无失活/卸载清理。EditorArea 已为每个 LogViewer 传入 `isActive`（当前 dockview 激活面板）。

## Decisions

- 选择 effect 依赖 `[isActive, onSelectedTextChange]`：非激活时调用 `onSelectedTextChange('')` 且不注册监听；激活时注册监听，并在 cleanup（失活切换/卸载依赖变化）移除监听并清空。
- 非激活面板的 cleanup 不执行清空（其 effect 未注册 cleanup），避免关闭隐藏标签时误清空当前激活面板的选择统计。
- 不修改 App 状态结构与其他调用方，行为对单面板/分屏均一致。

## Risks

- 低风险：仅影响隐藏面板选择上报与切换/关闭时清空；激活面板内选择/复制行为不变。
