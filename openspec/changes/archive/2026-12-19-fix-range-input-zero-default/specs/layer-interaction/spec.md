# Spec Delta

## ADDED Requirements

### Requirement: 范围配置控件忠实展示当前值

动态配置表单的 `range` 控件 SHALL 优先展示配置中的有限数值（包括合法 `0`），配置缺值时使用图层 schema 的 `field.value` 默认值（无默认则 100），并夹取到 `min/max` 范围；滑块位置与文本读数 MUST 使用同一有效值。MUST NOT 使用 `value || 100` 将 0 误判为缺失或忽略图层默认值。

#### Scenario: 不透明度为 0

- **WHEN** HIGHLIGHT 图层配置 `opacity=0` 且 schema `min=0,max=100,value=100`
- **THEN** 滑块值为 0，读数显示 `0%`

#### Scenario: 缺值采用图层默认值

- **WHEN** ROWTINT/JSON 高亮配置缺少 opacity 且 schema `min=5,max=50,value=20`
- **THEN** 滑块值为 20，读数显示 `20%`

#### Scenario: 越界值夹取到范围

- **WHEN** 配置 opacity 为 999 且 `max=50`
- **THEN** 滑块与读数均显示 50%
