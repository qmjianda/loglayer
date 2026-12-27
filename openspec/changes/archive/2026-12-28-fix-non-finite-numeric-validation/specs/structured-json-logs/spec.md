# structured-json-logs Delta

## ADDED Requirements

### Requirement: JSON 字段数值比较阈值必须为有限数值

`JSON_FIELD` 过滤与 `JSON_FIELD_HIGHLIGHT` 高亮在执行 `gt`/`lt` 或数值 `equals` 时，MUST 将阈值文本解析为有限浮点数；解析失败、`NaN`、`±Infinity` 或溢出为无穷大的科学计数法（如 `1e999`）MUST 视为无效配置：过滤图层不激活（保留全部行、不得隐藏或误匹配任何行），高亮不产出样式。两入口 MUST 使用同一有限数值判定语义。

#### Scenario: 非有限阈值不产生过滤或高亮

- **WHEN** 日志为 `{"v":1}`、`{"v":2}`、普通文本行与 `{"v":"x"}`，图层为 `JSON_FIELD{field:"v", operator:"lt", value:"1e999"}`（或 `gt`）
- **THEN** 过滤结果保留全部行（配置无效按 no-op 处理）
- **AND** 同一配置的 `JSON_FIELD_HIGHLIGHT` 不对任意行着色

#### Scenario: 合法有限阈值保持比较语义

- **WHEN** 阈值分别为 `1`、`1.5`、`1e2` 等有限数值
- **THEN** `gt`/`lt`/数值 `equals` 与既有比较结果一致
