# json-field-equality Specification

## Purpose

JSON 数值 equals 按数值语义比较（`1`/`1.0`/`1e0` 等价），字符串仍按字符串语义；后端 JSON_FIELD 过滤与前端 JSON_FIELD_HIGHLIGHT 高亮使用一致规则。

## Requirements

### Requirement: JSON 数值 equals 按数值语义比较

当 JSON 字段实际值为 int/float（布尔除外）时，`equals` SHALL 把输入匹配值解析为有限浮点数后比较；`1`、`1.0`、`1e0` MUST 互相等价。输入不是十进制数字、或实际值与输入数值不等时 MUST NOT 匹配。字符串值 MUST 继续按字符串语义（含 `ignoreCase`）比较，不得因可解析为数字而改为数值比较。前后端 JSON 字段过滤与高亮 MUST 使用相同语义。

#### Scenario: 等价数值表示

- **WHEN** 行内容为 `{"v":1.0}`，equals 输入为 `1` 或 `1e0`
- **THEN** 后端过滤与前端高亮均命中

#### Scenario: 不等数值与非数字

- **WHEN** 行内容为 `{"v":1.0}`，equals 输入为 `1.5` 或 `abc`
- **THEN** 不匹配且不抛错

#### Scenario: 字符串保持字符串语义

- **WHEN** 行内容为 `{"v":"1.0"}`，equals 输入为 `1`
- **THEN** 不匹配；输入为 `1.0` 时匹配

### Requirement: JSON 数值 equals 输入首尾空白在过滤与高亮中一致

当 JSON 字段实际值为数值时，`equals` 输入解析 MUST 忽略首尾空白（类似 `float()` 语义），使 `value=" 1 "` 与 `"1"` 等价；过滤图层与高亮渲染器 MUST 对该输入得到一致的匹配结果。

#### Scenario: 带空白数值 equals 命中

- **WHEN** 行为 `{"v":1}`，`field="v"`、`operator="equals"`、`value=" 1 "`
- **THEN** `JSON_FIELD` 过滤与 `JSON_FIELD_HIGHLIGHT` 均命中
