# Spec Delta

## ADDED Requirements

### Requirement: 自定义 unix/%s 时间格式支持小数秒

`TIME_RANGE` 图层的 `format` 为 `unix` 或 `%s` 时，除整数 Unix 秒/毫秒外 MUST 接受小数秒文本（含科学计数法）：数值大于 `1e12` 时按毫秒除以 1000 折算为秒，结果按旧 Python `datetime` 微秒精度取整为 UTC naive 时间；非法或非有限文本 MUST 返回解析失败。整数路径 MUST 保持既有 10 位秒/13 位毫秒精确语义不变。

#### Scenario: 10 位秒加小数

- **WHEN** 自定义 `TIME_RANGE` 使用 `format="unix"` 或 `"%s"` 捕获 `1705314645.123` 或 `1705314645.5`
- **THEN** 分别解析为 `2024-01-15T10:30:45.123` 与 `2024-01-15T10:30:45.500`

#### Scenario: 13 位毫秒加小数

- **WHEN** `format="unix"` 捕获 `1705314645123.5`
- **THEN** 解析为 `2024-01-15T10:30:45.123500`

#### Scenario: 非法文本

- **WHEN** `format="unix"` 捕获 `not-unix` 或非有限数值
- **THEN** 解析失败并按图层既有语义排除该行
