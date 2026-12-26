# Spec Delta

## ADDED Requirements

### Requirement: 快速时间戳提取与内置格式正则语义一致

时间过滤的快速提取路径 MUST 与内置时间戳格式语义一致：

- `standard` 与 `auto` 的 `YYYY-MM-DD` 与 `HH:MM:SS` 之间 MUST 接受一个或多个 ASCII 空白（空格/tab），`auto` 的 US 格式 `MM/DD/YYYY HH:MM:SS` 同样 MUST 接受一个或多个空白；
- `iso` MUST 仅接受 `T` 分隔；
- 与未锚定正则一致，合法时间戳从较长数字串尾部开始时（年份/月份/小时前仍有数字）MUST 仍能提取完整时间戳，不得仅回退为 1900 年时间-only 结果或返回缺失。

#### Scenario: 标准格式多空白分隔

- **WHEN** 日志行为 `2024-01-15  10:30:45 INFO double space` 或使用 tab 分隔
- **THEN** `auto` 与 `standard` 模式均解析为 `2024-01-15 10:30:45`
- **AND** US 格式 `01/15/2024   10:30:45` 在 `auto` 下解析为同一时间

#### Scenario: 数字前缀后的完整日期时间

- **WHEN** 日志行包含 `12024-01-15 10:30:45` 或 `12024-01-15T10:30:45Z`
- **THEN** `auto`/`standard`/`iso` 分别提取出 `2024-01-15 10:30:45`，而不是 1900 年时间-only 或缺失
