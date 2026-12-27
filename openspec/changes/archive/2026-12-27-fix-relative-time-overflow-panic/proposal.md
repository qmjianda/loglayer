# Proposal

## Why

`relative-time-config-safety` 要求相对时间配置换算结果非有限或超出范围时按非法配置 no-op 不过滤任何行；旧语义不得 panic。

原生 Rust `RELATIVE_TIME_FILTER` 仅校验 `milliseconds.is_finite() && milliseconds <= i64::MAX as f64`，随后直接执行 `base - Duration::milliseconds(milliseconds as i64)`。当 value 在 i64 毫秒范围内但 chrono `NaiveDateTime` 范围外时（如 `unit="days", value="100000000"` 约 8.64e15 ms，减去后年份约 -271950，低于 `NaiveDate::MIN_YEAR = -262143`），chrono 的 `Sub` 实现直接 `expect("NaiveDateTime - TimeDelta overflowed")` panic；宿主 `spawn_blocking` 收到错误但核心直接调用/测试直接崩溃。无论 `anchor=now` 还是 `latest` 均可触发。

先红：在 `relative_time_invalid_config_noop_and_exclude_older_false_keeps_all` 的非法配置列表加入 `{"unit":"days","value":"100000000","anchor":"now"}` 与 `anchor:"latest"`；初始 `compute_plan` 在 `layers.rs:476` panic（`NaiveDateTime - TimeDelta overflowed`）。

## What Changes

- 相对时间换算改用 `Duration::try_milliseconds` + `base.checked_sub_signed(duration)`；超范围/无法表示时返回 `Ok(None)` 让图层 no-op 保留全部行，不再 panic；`exclude_older=false` 与合法配置行为不变。
- 既有相对时间配置安全测试加入极端大数值（now/latest 两种锚点）覆盖。

## Capabilities

### Modified Capabilities

- `relative-time-config-safety`：单位换算结果超出 chrono 日期范围（而不仅 i64 毫秒上限）时也按非法/越界配置 no-op，不得 panic。

## Impact

- 核心引擎：`crates/loglayer-core/src/layers.rs`
- 无协议/前端变化、不改版本号。
