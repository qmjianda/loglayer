# Proposal

## Why

命令面板命令列表位于 `max-h-[60vh] overflow-y-auto` 滚动容器中；`CommandPalette` 的键盘上下移动、过滤导致选中索引变化时仅更新高亮相对于 `aria-selected`，没有把选中按钮滚动进可见区域。命令较多时用户按 ArrowDown 越过可视区域后，当前选中项不可见，无法确认 Enter 将执行哪条命令（先红测试：ArrowDown 选中“命令1”后其 `scrollIntoView` 未被调用）。

## What Changes

- 为命令按钮建立 `itemRefs`，在 `selectedIndex`/过滤结果/打开状态变化时对当前选中项调用 `scrollIntoView({ block: 'nearest' })`，使用 nearest 避免无谓居中式大滚动。
- 调用前检查 `scrollIntoView` 函数存在（兼容 jsdom/旧环境）。
- 新增 `CommandPalette.test.tsx` 长列表键盘导航选中项滚动可见回归测试。

## Capabilities

### Modified Capabilities

- `shortcut-discovery`：命令面板键盘导航/过滤后保持选中命令在可视区域内。

## Impact

- 前端：`frontend/src/components/CommandPalette.tsx`、`frontend/src/components/CommandPalette.test.tsx`；不改变命令执行、禁用项处理与过滤语义。
