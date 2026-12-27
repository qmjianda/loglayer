# Spec Delta

## ADDED Requirements

### Requirement: 自动时间戳快速解析遵循内置格式优先级

自动时间戳快速解析 (`time_format=auto`/缺失或未知回退) MUST 按内置格式优先级选择时间戳：ISO 8601（`T` 分隔，含小数/时区） > Standard（空格分隔 `YYYY-MM-DD HH:MM:SS[.frac]`） > US（`MM/DD/YYYY HH:MM:SS`） > 仅时间（`HH:MM:SS`） > Unix（10/13 位）。MUST NOT 因低优先级格式在行内更早出现而提前返回；同一优先级内取扫描到的首个可解析候选。快速解析结果 MUST 与参考 `extract_auto_timestamp` 在无时区歧义输入下一致。

#### Scenario: US 出现在前但 Standard 优先

- **WHEN** 日志行为 `01/15/2024 10:00:00 then 2024-01-15 12:00:00`
- **THEN** 快速解析返回 `2024-01-15T12:00:00` 而非 `10:00:00`

#### Scenario: Standard 出现在前但 ISO 优先

- **WHEN** 日志行为 `2024-01-15 10:00:00 then 2024-01-15T12:00:00Z`
- **THEN** 快速解析返回 `2024-01-15T12:00:00`（UTC naive）而非前面的空格标准时间

#### Scenario: 带毫秒的 ISO 优先于前序 Standard

- **WHEN** 日志行为 `2024-01-15 10:00:00,500 then 2024-01-15T12:00:00.250Z`
- **THEN** 快速解析返回 `2024-01-15T12:00:00.250`
