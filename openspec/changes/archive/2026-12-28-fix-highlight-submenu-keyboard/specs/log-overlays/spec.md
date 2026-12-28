## ADDED Requirements

### Requirement: 高亮色板子菜单支持层次化键盘开合与逐层关闭

高亮色板子菜单 SHALL 支持层次化键盘开合：焦点位于“高亮”触发项时，按下 `ArrowRight`、`Enter` 或 `Space` SHALL 展开子菜单并把焦点移入首个色块；子菜单内按下 `ArrowLeft` SHALL 仅收起子菜单并把焦点归还触发项，父级右键菜单 MUST 保持打开。子菜单展开且焦点位于高亮菜单内时，按下 `Escape` SHALL 仅收起子菜单、归还触发项焦点并阻止父级全局/文档级 Escape 处理器关闭整棵菜单；子菜单已收起时再次按下 `Escape` SHALL 关闭整棵右键菜单。鼠标悬停或点击展开 MUST NOT 抢走已聚焦元素。

#### Scenario: ArrowRight 进入小菜单

- **WHEN** 右键菜单打开且焦点位于“高亮”触发项，用户按下 `ArrowRight`（或 `Enter`/`Space`）
- **THEN** 色板子菜单展开、触发项 `aria-expanded=true`
- **AND** 焦点移动到子菜单首个色块

#### Scenario: ArrowLeft 逐层返回

- **WHEN** 焦点位于展开的高亮色板子菜单色块上，用户按下 `ArrowLeft`
- **THEN** 子菜单收起且触发项 `aria-expanded=false`
- **AND** 焦点回到“高亮”触发项，右键菜单仍保持打开

#### Scenario: Escape 逐层关闭且不触发全局放行

- **WHEN** 高亮色板子菜单展开且焦点位于其色块上，用户按下 `Escape`
- **THEN** 仅子菜单收起且焦点回到触发项，父级菜单保持打开
- **AND** 全局/文档级 Escape 监听不收到该事件
- **WHEN** 子菜单已收起后用户再次按下 `Escape`
- **THEN** 整棵右键菜单关闭并按既有规则归还焦点
