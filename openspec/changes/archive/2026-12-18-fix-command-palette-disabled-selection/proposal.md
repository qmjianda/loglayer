# Proposal

## Why

命令面板过滤结果的首个命令被禁用时（例如没有已关闭标签页时搜索分类“面板”，或过滤后当前选中项变成禁用项）：

- 过滤 effect 仅把 `selectedIndex` 限制在数组长度内，不会从禁用项移动到可用项；
- 视觉上首个禁用命令被高亮为 `aria-selected="true"`，用户直接按 Enter 执行到禁用项被静默忽略，即使后面存在可用命令；
- 用鼠标悬停选中某可用项后修改搜索词，若原索引对应新项变为禁用，也会停留在禁用项。

## What Changes

- `CommandPalette` 的选中索引校正 effect 依赖完整 `filteredCommands` 与 `selectableIndexes`；当前选中项为禁用命令时落到首个可用命令索引，无可用命令时保持有界索引。
- 新增回归测试：首个匹配命令禁用、第二个可用时，默认选中第二个并可直接 Enter 执行。

## Capabilities

### Modified Capabilities

- `app-shell-controls`：补充命令面板过滤结果选中首个可用命令的键盘执行契约。

## Impact

- 前端：`frontend/src/components/CommandPalette.tsx`、`frontend/src/components/CommandPalette.test.tsx`。
