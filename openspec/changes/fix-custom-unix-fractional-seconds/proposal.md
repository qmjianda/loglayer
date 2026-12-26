# Proposal

## Why

自定义 `TIME_RANGE` 图层使用 `format: "unix"` 或 `"%s"` 时，旧 Python `time_parse.parse_datetime` 通过 `float(text)` 支持小数秒（如 `1705314645.123`、`1705314645123.5`），并按 `>1e12` 折算毫秒；新 Rust `parse_with_format` 只调用整数 `parse_unix_text`，含小数点的 Unix 时间戳解析失败，导致所有对应行被过滤掉。

先红：新增 `time::tests::parse_with_format_unix_accepts_fractional_seconds`，`parse_with_format("1705314645.123", "unix")` 当前返回 `None`（期望 `2024-01-15T10:30:45.123`）。

## What Changes

- `time.rs` 新增 `parse_unix_flexible`：纯数字继续走精确整数 `parse_unix_text`（10 位秒/13 位毫秒）；小数/科学计数法按 `f64` 秒解析，大于 `1e12` 除以 1000，结果按旧 Python `datetime` 微秒精度取整并转为 UTC naive；非有限值/非法文本返回 `None`。
- `parse_with_format` 的 `unix`/`%s` 分支改用 `parse_unix_flexible`；其他自定义格式严格解析不变。
- 不改变自动检测 `parse_unix_text` 的 10/13 位整数语义。

## Capabilities

### Modified Capabilities

- `time-range-filtering`：自定义 `unix`/`%s` 时间格式支持小数秒并保持旧 Python 语义。

## Impact

- 核心：`crates/loglayer-core/src/time.rs`
- 协议/前端无变化、不改版本号。
