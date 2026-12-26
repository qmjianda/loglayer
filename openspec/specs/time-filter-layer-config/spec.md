# time-filter-layer-config Specification

## Purpose

约定时间过滤图层的默认边界（留空不限、默认 no-op）、TIME_RANGE_FILTER 的 `time_format` 格式选择语义，以及自定义时间范围图层的名称与过滤条摘要展示。

## Requirements

### Requirement: 时间过滤图层默认无边界不生效

时间过滤图层（TIME_RANGE 与 TIME_RANGE_FILTER）的起止时间默认值 SHALL 为空字符串；当起止均未填写时 MUST 为 no-op（保留所有行），仅在用户填写至少一个边界后过滤。

#### Scenario: 默认新建不隐藏日志

- **WHEN** 用户以空配置新建 TIME_RANGE 或 TIME_RANGE_FILTER 图层
- **THEN** 任意日志行（含无时间戳行）MUST 被保留，不得出现添加图层后日志立即清空

#### Scenario: 单边边界生效

- **WHEN** 仅填写起始边界 `2025-01-01 00:00:00` 且结束为空
- **THEN** 早于起始边界的行被过滤，晚于边界的行保留

#### Scenario: 显式边界行为不变

- **WHEN** 预设中已保存起止边界
- **THEN** 过滤结果 MUST 与修复前一致，包含边界语义不变

### Requirement: time_format 限定时间戳解析格式

TIME_RANGE_FILTER 图层 SHALL 按 `time_format` 配置选择时间戳模式：`auto` 全部内置格式、`iso` 仅 ISO 8601、`standard` 空格日期时间（含毫秒/逗号毫秒）、`unix` 仅 10 位 Unix 秒时间戳；未知或缺失值回退 `auto`。

#### Scenario: iso 模式排除其它格式

- **WHEN** `time_format="iso"` 且日志行同时含 ISO 与空格日期时间行
- **THEN** 仅 ISO 行被解析并判断范围，空格日期行按未找到时间戳处理（`exclude_outside_range=true` 时排除）

#### Scenario: standard 模式

- **WHEN** `time_format="standard"`
- **THEN** `YYYY-MM-DD HH:MM:SS`、带小数毫秒与逗号毫秒行可解析，带 `T` 的 ISO 行不匹配

#### Scenario: unix 模式

- **WHEN** `time_format="unix"` 且起止为 Unix 秒边界
- **THEN** 10 位秒时间戳行按范围保留，日期字符串行不匹配

#### Scenario: auto 与未知值回退

- **WHEN** `time_format="auto"` 或未知值
- **THEN** 所有内置时间戳格式均可解析，保持原有自动识别行为

### Requirement: 自定义时间范围图层可区分展示

TIME_RANGE 图层 SHALL 显示为“自定义时间范围”；顶部过滤条对其展示起止摘要（空边界标注“不限”），起止均为空时仅显示图层名，不得把默认时间正则当作过滤条件摘要。

#### Scenario: 自定义时间图层摘要

- **WHEN** 过滤条展示 TIME_RANGE 图层且 `start="2026-01-01 00:00:00"`、`end=""`
- **THEN** 摘要显示 `2026-01-01 00:00:00 ~ 不限`

#### Scenario: 无边界回退名称

- **WHEN** TIME_RANGE 图层起止均为空（仅有默认 pattern）
- **THEN** 过滤条仅显示图层名称，不显示正则表达式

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
