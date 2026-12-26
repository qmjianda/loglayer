# Proposal

## Why

`TIME_RANGE`（自定义时间范围）在新引擎中存在两处与旧 Python `TimeRangeMatcher` 不一致的解析语义：

1. **格式解析过宽**：`time.rs::parse_with_format` 在指定格式失败后自动追加小数秒/时区候选，并最终回退到通用自动解析 `parse_datetime_text`；因此配置 `format="%Y-%m-%d %H:%M:%S"` 时，`2024-01-15T11:00:00`（T 分隔）和 `2024-01-15 11:00:00.500`（未声明小数）也被接受，而旧实现按 `strptime` 严格拒绝。另外 chrono `%z` 不接受 `Z`、`%f` 将少于 9 位数字按纳秒而非微秒小数解释，与 Python strptime 语义不同。
2. **边界解析单边生效**：旧 `TimeRangeMatcher.__init__` 在任一边界解析失败时清空全部边界并 no-op；Rust 分别解析起止，`start` 合法而 `end` 非法时仍按 `start` 裁剪日志。

先红：新增 `layers::tests::time_range_custom_format_is_strict_and_invalid_bound_keeps_all_rows`（初始返回 `[0,1,2]` 期望 `[0]`）与 `time::tests::parse_with_format_is_strict_without_generic_fallback`（ISO 分隔符不符仍被解析）。

## What Changes

- `parse_with_format` 仅按指定格式严格解析（`unix`/`%s` 保留 Unix 整数解析），移除自动小数秒/时区候选与通用回退。
- 为兼容 Python strptime：`%z` 映射 chrono `%#z`（接受 `Z` 与偏移）；`%f` 映射为小数语义 `%.f` 并保留显式 `.`/逗号分隔与 1-6+ 位小数数值缩放。
- `parse_layers` 解析 `TIME_RANGE` 起止边界：任一边界填写但解析失败则整体 `Ok(None)`（no-op 保留所有行）。
- 其他时间图层（`TIME_RANGE_FILTER`/`RELATIVE_TIME_*`）与自动检测逻辑不变。

## Capabilities

### Modified Capabilities

- `time-range-filtering`：`TIME_RANGE` 自定义格式必须严格匹配，起止任一边界无效时整体 no-op。

## Impact

- 核心：`crates/loglayer-core/src/layers.rs`、`crates/loglayer-core/src/time.rs`
- 协议/前端无变化、不改版本号。
