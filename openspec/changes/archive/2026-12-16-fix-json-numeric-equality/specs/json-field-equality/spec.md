# json-field-equality Delta

## ADDED Requirements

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
