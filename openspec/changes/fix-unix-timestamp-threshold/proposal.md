# Proposal

## Why

`time-range-filtering` 要求自定义 `unix`/`%s` 格式按旧 Python 语义解析：数值大于 `1e12` 按毫秒除以 1000，否则按秒；整数路径保持 10 位秒/13 位毫秒精确语义。旧 Python 实现为 `value = float(text); if value > 1e12: value /= 1000`。

原生 Rust `parse_unix_text` 却按**字符串位数**判断毫秒（`digits.len() >= 12`）：12 位整数 `170531464512`（约 1.7e11，小于 1e12）被误当成毫秒解析为 `1975-05-28T17:51:04.512`；旧 Python / Rust 浮点小数路径均按秒解析为 `7373-12-04T19:15:12`，导致同一数值的整数写法与小数写法（`170531464512.5`）结果相差数千年。

先红：新增 `time::tests::parse_with_format_unix_treats_twelve_digit_values_below_1e12_as_seconds`，初始 `parse_with_format("170531464512", "unix")` 返回 `1975-05-28T17:51:04.512`（期望 `7373-12-04T19:15:12`）。

## What Changes

- `parse_unix_text` 改为数值阈值判断：`raw > 1_000_000_000_000` 时按毫秒拆分 `(raw/1000, (raw%1000)*1e6 ns)`，否则按秒 `(raw, 0)`；与旧 Python `float(value) > 1e12` 及浮点路径一致。
- 10 位秒与 13 位毫秒（除恰好等于 `1e12` 的边界外）行为不变；新增单测覆盖 12 位整数 `unix`/`%s`/`parse_unix_text`、12 位小数一致性与 13 位毫秒精确性。

## Capabilities

### Modified Capabilities

- `time-range-filtering`：`unix`/`%s` 的毫秒判定按数值是否大于 `1e12`，不再按位数；12 位整数按秒解析。

## Impact

- 核心引擎：`crates/loglayer-core/src/time.rs`
- 无协议/前端变化、不改版本号。
