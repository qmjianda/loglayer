# Spec Delta

## ADDED Requirements

### Requirement: time_format 严格限定时间戳解析模式

`TIME_RANGE_FILTER.time_format` MUST 真实限定可识别的时间戳：`iso` 仅接受 `YYYY-MM-DDTHH:MM:SS[.frac][Z|±HH:MM|±HHMM]`（小数点或逗号毫秒）；`standard` 仅接受 `YYYY-MM-DD HH:MM:SS[.frac]`（空格分隔、可选点/逗号毫秒，忽略其后时区后缀按 naive 处理）；`unix` 仅接受 10/13 位 Unix 时间戳；`auto` 或未知/缺失值使用全部内置格式（ISO、标准、US、时间、Unix）。块时间摘要缓存键 MUST 使用同一归一化格式键，`iso`/`standard`/`unix`/`auto` 互不混用。

#### Scenario: iso 模式排除其它格式

- **WHEN** `time_format="iso"` 且文件同时含 ISO 与空格标准格式及 Unix 时间戳行
- **THEN** 仅 ISO 行被解析并参与过滤
- **AND** 空格标准与 Unix 行因无 ISO 时间戳被排除（默认 exclude_outside_range=true）

#### Scenario: standard 模式仅接受空格格式

- **WHEN** `time_format="standard"`
- **THEN** `YYYY-MM-DD HH:MM:SS`、`.123` 与 `,123` 毫秒行被解析
- **AND** ISO（`T` 分隔）与纯 Unix 时间戳行不被解析

#### Scenario: unix 模式仅接受 Unix 时间戳

- **WHEN** `time_format="unix"` 且范围为 Unix 秒/毫秒边界
- **THEN** 仅 10/13 位 Unix 时间戳行被解析匹配
- **AND** 标准日期时间行不被解析

#### Scenario: auto/未知格式回退全部内置格式

- **WHEN** `time_format` 为 `auto`、`bogus` 或缺失
- **THEN** ISO、标准、US、时间与 Unix 行均可被解析
