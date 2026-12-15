# relative-time-config-safety Specification

## Purpose

相对时间过滤仅接受有限正数 value 与 minutes/hours/days 单位；非法配置保持 cutoff 为空并不过滤任何行，reset 后同样 no-op；合法配置继续按当前时间减 N 单位过滤。

## Requirements

### Requirement: 相对时间非法配置安全 no-op

`RELATIVE_TIME_FILTER` SHALL 仅接受有限正数 `value` 与 `unit ∈ {minutes, hours, days}`。配置非法时 MUST 不设置 cutoff、不过滤任何行；`reset()` 后同样保持 no-op。合法配置 MUST 继续按“当前时间 - N 单位”过滤。

#### Scenario: 非法 unit

- **WHEN** unit 为 `weeks`、空字符串或大写 `HOURS`
- **THEN** 过滤任意历史/当前行均保留，cutoff 为空

#### Scenario: 非法 value

- **WHEN** value 为 `0`、`-1`、`abc`、`nan` 或 `inf`
- **THEN** 不过滤任何行

#### Scenario: reset 不复活非法值

- **WHEN** 非法配置调用 reset
- **THEN** cutoff 仍为空

#### Scenario: 合法配置

- **WHEN** unit=hours、value=1，cutoff 设为 2024-01-01
- **THEN** 2024-06-01 行保留，2023-12-31 行排除
