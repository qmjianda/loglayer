# Spec Delta

## ADDED Requirements

### Requirement: 检视台折叠标题反馈与 Escape 作用域

系统 SHALL 使右侧操作台折叠标题箭头方向与展开状态一致（展开时向下、折叠时向右）。Escape 取消图层选中的行为 MUST 仅作用于非输入态的操作台焦点，输入控件或已消费 Escape 的子控件 MUST NOT 触发取消选中。

#### Scenario: 折叠箭头与展开状态一致

- **WHEN** 图层区处于展开状态且书签区处于折叠状态
- **THEN** 图层区标题箭头旋转向下
- **AND** 书签区标题箭头保持向右
- **WHEN** 分别点击切换展开/折叠
- **THEN** 两个标题箭头方向随状态同步反转

#### Scenario: 输入态 Escape 不取消选中

- **WHEN** 用户在图层重命名输入框、保存预设输入框或配置表单输入框内按下 Escape
- **THEN** 仅退出当前编辑/关闭浮层
- **AND** 当前选中图层保持选中，配置区不回到空态

#### Scenario: 非输入态 Escape 取消选中

- **WHEN** 焦点位于操作台内非输入区域且存在选中图层时按下 Escape
- **THEN** 当前选中图层取消选中，配置区显示空态
