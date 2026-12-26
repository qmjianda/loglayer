# Spec Delta

## ADDED Requirements

### Requirement: 时间解析对非 ASCII 输入安全无 panic

任意时间戳解析入口（`parse_datetime_text`、`parse_with_format`、时间图层边界解析与自定义时间格式解析）在接收到包含非 ASCII 字符、且无法解析为时间戳的文本时 MUST 返回 `None`（由调用方按既有语义处理），不得因按固定字节偏移切片触发 UTF-8 字符边界 panic；合法带 `Z`、`±HH:MM`、`±HHMM` 时区后缀的时间戳解析结果 MUST 保持不变。

#### Scenario: 纯非 ASCII 或非 ASCII 后缀不 panic

- **WHEN** 时间解析输入为 `"中文x"`、`"中文"`、`"2024-01-15 10:30:45 中文"` 或 `"2024-01-15T10:30:45+08:00 日志"`
- **THEN** 解析返回 `None` 且不抛出 panic

#### Scenario: 自定义格式回退不 panic

- **WHEN** `parse_with_format("2024-01-15 10:30:45 错误", "%Y-%m-%d %H:%M:%S")` 在通用解析中回退
- **THEN** 返回 `None` 且不抛出 panic

#### Scenario: 合法时区偏移继续解析

- **WHEN** 输入为 `"2024-01-15T10:30:45+0800"` 或 `"2024-01-15T10:30:45+08:00"`
- **THEN** 解析为同一 UTC 时刻 `2024-01-15T02:30:45`
