# Proposal

## Why

Rust 实现 `time_index::parse_time_for_filter` / `time_format_key` 只区分 `unix` 与其它，所有 `iso`、`standard` 以及未知配置都按 `auto` 解析；`openspec/specs/time-filter-layer-config/spec.md` 要求 `time_format` 限定时间戳模式（`auto` 全部内置格式、`iso` 仅 ISO 8601、`standard` 空格日期时间含毫秒/逗号毫秒、`unix` 仅 10/13 位 Unix 时间戳、未知回退 `auto`），旧 Python 实现也有对应 `_FORMAT_PATTERNS`。当前在 `iso`/`standard` 选区下会把其它格式行误纳入统计/过滤，块时间摘要缓存也共用一个 `auto` 键。

先红：
- `time_index::tests::time_format_restricts_timestamp_patterns` 初始失败：`parse_time_for_filter("2024-06-01 12:00:00 INFO standard", "iso")` 返回 Some（应 None）；
- `layers::tests::time_range_filter_honors_time_format_selection` 初始失败：`time_format=iso` 可见行为 `[0,1,2]`（应仅 ISO 行 `[0]`）。

## What Changes

- `time_format_key` 区分 `iso`/`standard`/`unix`，其它映射 `auto`；块时间摘要缓存键与解析使用同一归一化键（不同格式不再共用 `auto` 摘要）。
- `time::fast_parse_date_time_at` 支持强制分隔符（ISO 要求 `T`、标准要求空格）与 `allow_tz` 开关；新增 `extract_iso_timestamp_fast`（仅 ISO 8601，含毫秒/时区）与 `extract_standard_timestamp_fast`（空格日期时间，含点/逗号毫秒，忽略时区后缀按 naive 处理，对齐旧模式）。
- `parse_time_for_filter` 按 `time_format_key` 分发：`unix` 走 Unix 正则/解析，`iso`/`standard` 走对应快速解析，`auto`/未知走既有自动扫描。
- 新增核心解析模式与图层过滤回归测试。

## Capabilities

### Modified Capabilities

- `time-filter-layer-config`：`time_format` 必须真实限定 `iso`/`standard`/`unix` 解析格式并隔离块时间摘要缓存键。

## Impact

- 核心：`crates/loglayer-core/src/time.rs`、`crates/loglayer-core/src/time_index.rs`
- 协议/前端无变化、不改版本号。
