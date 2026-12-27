# Proposal

## Why

`time-range-filtering` 要求内置常见时间戳的快速解析路径在相同输入下产出与变更前/参考解析一致的结果；旧 Python `TIMESTAMP_PATTERNS` 按固定格式优先级逐模式 `search`：ISO (`T`) → Standard (`YYYY-MM-DD HH:MM:SS`) → US (`MM/DD/YYYY HH:MM:SS`) → 仅时间 → Unix。

原生 Rust 生产路径 `parse_time_for_filter(auto)` 调用 `extract_auto_timestamp_fast`，它从左到右扫描行，遇到第一个可解析的日期/US 就立即返回，未遵守格式优先级：

- 行 `"01/15/2024 10:00:00 then 2024-01-15 12:00:00"`：旧/参考实现 Standard 优先返回 12:00，fast 先遇到 US 返回 10:00；
- 行 `"2024-01-15 10:00:00 then 2024-01-15T12:00:00Z"`：旧/参考实现 ISO 优先返回 UTC 12:00，fast 返回前面的空格 Standard 10:00；
- 行 `"2024-01-15 10:00:00,500 then 2024-01-15T12:00:00.250Z"` 同样应返回 ISO 12:00.250。

影响 `TIME_RANGE_FILTER(auto)`、`RELATIVE_TIME_FILTER` 与 `SourceFile::latest_timestamp` 的行保留/边界/最新时间判断。

先红：新增 `time::tests::auto_timestamp_fast_parser_keeps_builtin_format_priority`；初始第一个用例 fast 返回 `Some(2024-01-15T10:00:00)`（期望 12:00）。

## What Changes

- `extract_auto_timestamp_fast` 保持单次从左到右扫描，但按类别收集首个可解析候选并遵循优先级返回：ISO 候选可立即返回（最高优先级）；Standard、US、仅时间、Unix 分别记录首个有效候选，扫描结束按 `Standard > US > time-only > Unix` 顺序返回。
- ISO 使用严格 `T` 分隔（`Some(b'T')`），Standard 使用空格分隔（`Some(b' ')`）并保留既有偏移解析行为。
- 新增核心单测覆盖 US 在前/Standard 在后、Standard 在前/ISO 在后、逗号毫秒 Standard 在前与 ISO 毫秒在后，并同时断言与参考 `extract_auto_timestamp` 一致。

## Capabilities

### Modified Capabilities

- `time-range-filtering`：自动时间戳快速解析必须遵循内置格式优先级（ISO > Standard > US > 仅时间 > Unix），不按行内首次出现顺序提前返回低优先级格式。

## Impact

- 核心引擎：`crates/loglayer-core/src/time.rs`
- 无协议/前端变化、不改版本号。
