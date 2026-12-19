# Spec Delta

## ADDED Requirements

### Requirement: 颜色配置控件对脏值与缺省值安全回退

动态配置表单的颜色控件 SHALL 只把非空字符串作为当前颜色展示；配置值为 `null`、对象、数字或空串时 MUST 回退默认色 `#3b82f6` 且不得抛异常。颜色字段配置缺省时 SHALL 使用图层 schema 的 `field.value` 默认色（无默认则 `#3b82f6`）。色板选中态、系统取色器值与色块背景 MUST 使用同一归一化颜色。

#### Scenario: 持久化颜色为 null

- **WHEN** 图层配置 `color=null` 被渲染到颜色控件
- **THEN** 控件显示默认色 `#3B82F6`
- **AND** 默认色板为选中态
- **AND** 渲染不抛异常

#### Scenario: 颜色字段缺省采用图层默认色

- **WHEN** ROWTINT/JSON 高亮配置缺少 `color` 且 schema `value='#ef4444'`
- **THEN** 颜色控件显示 `#EF4444`

#### Scenario: 对象脏值不崩溃

- **WHEN** 图层配置 `color` 为对象等非字符串值
- **THEN** 颜色控件回退到 schema 默认色或内置默认色，配置表单保持可用
