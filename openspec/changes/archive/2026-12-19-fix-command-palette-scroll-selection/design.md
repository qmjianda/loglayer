# Design

## Context

命令面板通过 `filteredCommands[selectedIndex]` 执行 Enter，但列表溢出滚动时无视图跟随；用户键盘导航时选中项滑出视口。与页面内其他键盘列表（CommandPalette 唯一超长命令入口）不一致。

## Decisions

- 用数组 ref 记录每条命令按钮节点（`itemRefs.current[idx]`）；在 `useEffect` 中随 `isOpen/selectedIndex/filteredCommands` 变化调用 `node.scrollIntoView({ block: 'nearest' })`。
- `block: 'nearest'` 仅在需要时滚动，避免鼠标移入或首次打开时产生跳动；用 `typeof node.scrollIntoView === 'function'` 保护非浏览器测试环境。
- 不改 `aria-selected`、禁用项跳过逻辑与命令执行顺序。

## Risks

- 低：仅新增滚动跟随 effect；测试覆盖键盘移动，全量门禁与相关 e2e 验证。
