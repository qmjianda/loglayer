# Proposal

## Why

上一轮修复的 F2 输入态守卫只覆盖 `useUIState` 中可选书签回调（App 实际未传入），真实生效的全局 F2 监听在 `useBookmarkLogic`：

- 在 input/textarea/select/contentEditable 内按 F2 仍触发书签导航并 `preventDefault`，打断输入/编辑；
- 图层行等组件已处理 F2（如重命名）并 `preventDefault` 后，window 监听仍重复导航书签；
- `useUIState`/`useCommands` 各自内联输入态判断，语义不全（不含 select）且重复。

## What Changes

- 新增共享 `isEditableEventTarget`（INPUT/TEXTAREA/SELECT/contentEditable）。
- `useBookmarkLogic` F2 监听在输入态或事件已 `defaultPrevented` 时让位且不 preventDefault。
- `useUIState`、`useCommands` 改用共享判断，统一含 select 的输入态守卫。
- 补 `useBookmarkLogic` 与 `keyboard` 工具回归测试。

## Capabilities

### Modified Capabilities

- `shortcut-discovery`：补充全局 F2/快捷键输入态与已消费事件让位契约。

## Impact

- 前端：新增 `utils/keyboard.ts`；修改 `hooks/useBookmarkLogic.ts`、`hooks/useUIState.ts`、`hooks/useCommands.ts` 及测试。
