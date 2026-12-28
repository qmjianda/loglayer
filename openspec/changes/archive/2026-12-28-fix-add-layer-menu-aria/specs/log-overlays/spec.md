## ADDED Requirements

### Requirement: 自研弹出菜单声明 ARIA 菜单语义并支持方向键 roving 聚焦

自研弹出菜单（日志右键菜单、添加图层菜单及其高亮色板子菜单）SHALL 声明 `role="menu"` 与可访问名称，全部可操作菜单项 SHALL 声明 `role="menuitem"`；打开时 SHALL 聚焦首个菜单项并建立 roving tabindex，使任一时刻仅当前激活项 `tabIndex=0`、其余菜单项 `-1`。菜单容器 SHALL 响应 `ArrowDown`/`ArrowUp` 在菜单项间循环聚焦、`Home`/`End` 聚焦首/末项；触发按钮 SHALL 声明 `aria-haspopup="menu"` 并随菜单开合同步 `aria-expanded`。焦点态 SHALL 在明暗主题下使用主题 token 保持可见。

#### Scenario: 添加图层菜单语义与触发状态

- **WHEN** 用户点击“添加图层”触发按钮
- **THEN** 触发按钮 `aria-expanded` 变为 `true` 且声明 `aria-haspopup="menu"`
- **AND** 展开的菜单暴露 `role="menu"` 与可访问名称“添加图层”，每个可操作按钮暴露 `role="menuitem"`

#### Scenario: 方向键循环与唯一 roving tabindex

- **WHEN** 添加图层菜单打开且焦点位于首个菜单项，用户按下 ArrowDown、End、Home 或 ArrowUp
- **THEN** 焦点按菜单项顺序循环移动（首项向上回绕到末项），不落入分组标题等非菜单项
- **AND** 菜单内始终只有一个 `role="menuitem"` 的 `tabIndex=0`

#### Scenario: 高亮色板子菜单语义

- **WHEN** 日志右键菜单中的“高亮”子菜单展开
- **THEN** 色板容器暴露 `role="menu"` 与可访问名称“高亮颜色”，色块按钮暴露 `role="menuitem"`
- **AND** 右键菜单的方向键/Home/End 与 Tab 循环可覆盖色板子项

#### Scenario: 浅色主题焦点与菜单对比度

- **WHEN** 浅色主题下打开添加图层菜单并聚焦菜单项
- **THEN** 菜单背景、文字与焦点可见态使用浅色主题 token 且保持可读对比度
