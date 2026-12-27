# Proposal

## Why

时间边界解析、快速日志时间戳解析与前端边界校验对非法时区偏移和数值边界的接受范围不一致：

- `parse_datetime_text` 的 `parse_offset` 不校验小时/分钟范围，`+24:00`、`+23:60`、`+99:99`、`+2400`、`+0860` 会被当作合法偏移换算日期，而前端 `isValidIsoBound` 明确拒绝小时 >23 或分钟 >59。
- `fast_parse_date_time_at` 对形状完整但数值越界的偏移（ISO/auto 快速路径）同样静默换算日期；对部分不完整偏移又回落为 naive，与参考解析不一致。
- 前端 `isValidTimeBound` 用通用 `NUMBER_PATTERN` 接受任意数字作为时间边界（`123`、`1.5`、`-1705312200`、`1e9`、11 位数字），但后端 `parse_datetime_text` 只解析 10 位秒 / 13 位毫秒 Unix 时间戳；校验通过后边界在后端返回 `None`，过滤条件被静默忽略（只按另一边或不过滤），产生错误可见行。
- 畸形边界可通过 RPC/导入预设绕过前端校验，把非法偏移换算成另一时刻并错误裁掉日志行。

以上违反 `time-filter-timezone` 的前后端格式一致与严格校验日期字段要求，以及 `time-filter-layer-config` 的快速/参考解析一致性要求。

## What Changes

- 新增共享校验 `valid_timezone_offset_parts(hours, minutes)`（小时 00-23、分钟 00-59），`parse_offset` 与 `fast_parse_date_time_at` 共用：越界偏移按非法时间处理，不再静默换算日期；ISO 快速路径返回 `None`，auto 模式回落行为与参考 `extract_auto_timestamp` 一致。
- 前端 `TIME_RANGE_FILTER` 数值边界校验收紧为后端实际支持的 `10 位秒 | 13 位毫秒` Unix 时间戳（`UNIX_BOUND_PATTERN`），其他数字/小数/负数/科学计数法提示“开始/结束时间格式无效”。
- 新增先红后绿回归：核心时间解析（边界 + ISO/auto 快速解析 + 偏移越界/合法上界）、核心 TIME_RANGE_FILTER 端到端过滤、前端 `layerValidation` 数值边界用例。

## Capabilities

### Modified Capabilities

- `time-filter-timezone`：新增时区偏移范围与边界数值格式前后端一致 Requirement（非法偏移拒绝、合法上界与新数值边界保持）。

## Impact

- 核心解析：`crates/loglayer-core/src/time.rs`
- 前端校验：`frontend/src/utils/layerValidation.ts`
- 测试：`crates/loglayer-core/src/time.rs`、`crates/loglayer-core/src/layers.rs`、`frontend/src/utils/layerValidation.test.ts`
- 协议/宿主/版本号/依赖无变化
