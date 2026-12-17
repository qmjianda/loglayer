# Spec Delta

## ADDED Requirements

### Requirement: 全局 F2 书签导航让位输入态与已消费事件

全局 F2/Shift+F2 书签导航监听 SHALL 在事件目标为 input/textarea/select/contentEditable 控件时让位（不触发导航、不 `preventDefault`）；事件已被其他处理器 `preventDefault` 时 MUST 跳过，避免与图层行 F2 重命名等操作冲突。非输入区域正常触发下一个/上一个书签导航。

#### Scenario: 输入控件内按 F2

- **WHEN** 焦点位于 input、textarea、select 或 contentEditable 元素内并按下 F2
- **THEN** 不调用书签导航接口
- **AND** 事件不被全局处理器 `preventDefault`

#### Scenario: 图层行重命名消费 F2

- **WHEN** 图层行处理器响应 F2 重命名并调用 `preventDefault`
- **THEN** window 级书签导航监听跳过该事件

#### Scenario: 普通区域 F2 导航

- **WHEN** 焦点不在可编辑控件且按 F2 / Shift+F2
- **THEN** 分别导航到下一个 / 上一个书签
