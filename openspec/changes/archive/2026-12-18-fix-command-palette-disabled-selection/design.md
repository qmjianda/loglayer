# Design

## Context

命令面板同时支持键盘（↑/↓ + Enter）与鼠标（点击/悬停）。`moveSelection` 已通过 `selectableIndexes` 跳过禁用命令，但初始选中与过滤后的校正只按数组长度截断，没有跳过禁用项。

## Decisions

- 将 `selectableIndexes` 计算移到校正 effect 之前，effect 依赖 `[filteredCommands, selectableIndexes]`。
- 校正逻辑：空列表返回 0；无可用命令时返回 `min(prev, len-1)`；当前有界索引指向禁用命令时返回 `selectableIndexes[0]`（首个可用项），否则保持用户/键盘选择。
- 仅改变选中落点，不改变禁用命令的 `execute` 守卫、点击禁用项不执行、过滤匹配与 aria-selected 渲染语义。

## Risks

- 低风险：用户在可用命令间移动的选择保持不变；仅在原索引无效或禁用时自动落到首个可用命令，新增测试与既有过滤/禁用测试覆盖。
