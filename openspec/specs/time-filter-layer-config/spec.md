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
