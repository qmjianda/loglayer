# Spec Delta

## ADDED Requirements

### Requirement: JSON 数值 equals 输入首尾空白在过滤与高亮中一致

当 JSON 字段实际值为数值时，`equals` 输入解析 MUST 忽略首尾空白（类似 `float()` 语义），使 `value=" 1 "` 与 `"1"` 等价；过滤图层与高亮渲染器 MUST 对该输入得到一致的匹配结果。

#### Scenario: 带空白数值 equals 命中

- **WHEN** 行为 `{"v":1}`，`field="v"`、`operator="equals"`、`value=" 1 "`
- **THEN** `JSON_FIELD` 过滤与 `JSON_FIELD_HIGHLIGHT` 均命中
