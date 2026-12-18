# Spec Delta

## ADDED Requirements

### Requirement: 命令面板键盘选中项保持可见

命令面板在键盘上下导航或过滤结果变化后，SHALL 将当前选中命令按钮滚动到滚动容器可见区域内（`scrollIntoView({ block: 'nearest' })`），确保长列表中用户能持续看到当前高亮与 Enter 将执行的命令。

#### Scenario: 长列表方向键导航自动滚动

- **WHEN** 命令面板包含超出可视高度的命令列表，用户按 ArrowDown 选中下一条命令
- **THEN** 该选中按钮的 `aria-selected` 为 true
- **AND** 对该按钮调用 `scrollIntoView({ block: 'nearest' })`

#### Scenario: 过滤后选中项仍可见

- **WHEN** 用户输入关键词过滤命令，选中索引被校正到有效可用项
- **THEN** 新选中项滚动到可见区域
- **AND** 禁用项仍不会成为选中项或被执行
