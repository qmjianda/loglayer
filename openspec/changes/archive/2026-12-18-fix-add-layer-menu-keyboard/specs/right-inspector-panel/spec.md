# Spec Delta

## ADDED Requirements

### Requirement: 添加图层菜单与工具栏键盘可操作

右侧操作台的“添加图层”触发按钮、“新建分组”按钮以及添加图层下拉中的内置图层、插件图层、预设应用/删除菜单项 MUST 为 `type="button"` 并通过 `click` 事件激活，使键盘 Enter/Space 与鼠标点击行为一致。菜单打开后 SHALL 将焦点移入首个菜单项，并 SHALL 在捕获阶段响应 Escape 关闭菜单且阻止事件继续冒泡到全局处理器。

#### Scenario: 键盘激活菜单项

- **WHEN** 菜单项按钮获得焦点后用户按 Enter 或 Space（浏览器派发 click），或鼠标点击该按钮
- **THEN** 内置/插件图层调用 `onAddLayer`、预设项调用 `onApplyPreset`、删除按钮调用 `onDeletePreset`
- **AND** 需要关闭菜单的操作调用 `onClose`

#### Scenario: 打开菜单后焦点进入首个菜单项

- **WHEN** 添加图层下拉挂载显示
- **THEN** 首个菜单项按钮获得焦点

#### Scenario: Escape 关闭菜单不触发全局行为

- **WHEN** 菜单打开时按下 Escape
- **THEN** 菜单调用 `onClose`
- **AND** 事件被 `preventDefault` 与 `stopPropagation`，不会继续触发全局 Escape 清空搜索/收起查找条

#### Scenario: 工具栏按钮键盘激活

- **WHEN** 用户通过 Enter/Space（click）激活“添加图层”触发按钮或“新建分组”按钮
- **THEN** 前者打开/关闭添加图层下拉，后者调用 `onAddLayer(LayerType.FOLDER)`
