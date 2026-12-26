# Proposal

## Why

原生 Rust 实现的 `RELATIVE_TIME_FILTER` 在配置解析与 `exclude_older` 语义上偏离既有规格（`relative-time-config-safety`、`relative-time-exclude-older`、`relative-time-latest-anchor`）与旧 Python/前端默认行为：

1. **非法配置被静默当作合法值过滤**：`layers.rs::compile_condition` 把未知 `unit`（`weeks`/`HOURS`/空串）落入 `_ => value` 当作分钟；`value=0` 得到 cutoff=now（过滤几乎所有行）；`value=-1` 得到未来 cutoff；未知 `anchor`（如 `weeks`）落入 `else` 当作 `now` 过滤。规格要求非法配置整体 no-op（不设置 cutoff、不过滤任何行）。
2. **`exclude_older=false` 语义相反**：`relative_matches` 对可解析行判断 `ts < cutoff`，把新于 cutoff 的行隐藏；规格与旧实现要求关闭「排除更早的日志」时保留全部行（旧行、新行、缺失时间戳行均保留）。
3. **缺省字段未按前端默认处理**：前端 `getLayerConfigIssues` 对 `{}` 视为合法（value 默认 1、unit 默认 hours、anchor 默认 now），后端却把缺失 value 视为 no-op；例如 `{"anchor":"latest"}` 不过滤任何行。

先红：`layers::tests::relative_time_invalid_config_noop_and_exclude_older_false_keeps_all` 初始失败：`{"unit":"weeks","value":"2"}` 返回可见行 `[]`（期望全部 `[0,1,2]`），后续非法 value/anchor、`exclude_older=false`、缺省值断言同样失败。

## What Changes

- `compile_condition` 的 `RELATIVE_TIME_FILTER` 分支重写配置解析：
  - `anchor` 缺省/null→`now`，仅接受 `now`/`latest`，其它值 no-op；`unit` 缺省/null→`hours`，仅接受 `minutes`/`hours`/`days`，其它值 no-op；`value` 缺省/null→`1`，必须可解析为有限正数（拒绝 0/负数/非数/NaN/Inf/bool/非法字符串），否则 no-op；单位换算溢出（非有限或超出 i64 毫秒范围）no-op。
  - `exclude_older=false` 直接返回无过滤条件（不计算 cutoff/不触发最新时间戳扫描），保持全部行可见。
- `relative_matches` 明确 `exclude_older=false` 返回 true；`exclude_older=true` 时缺失/无法解析时间戳行返回 false，其余按 `ts >= cutoff`。
- 新增核心测试覆盖全部非法配置、`exclude_older=false` 全保留、缺省字段配合 `anchor=latest` 默认最近 1 小时。

## Capabilities

### Modified Capabilities

- `relative-time-config-safety`：非法 unit/value/anchor 严格 no-op；缺省字段按前端默认（hours/1/now/1）。
- `relative-time-exclude-older`：`exclude_older=false` 保留旧行、新行与缺失时间戳行。
- `relative-time-latest-anchor`：缺省 value/unit 搭配 `anchor=latest` 默认最近 1 小时生效。

## Impact

- 核心：`crates/loglayer-core/src/layers.rs`
- 协议/前端无变化、不改版本号。
