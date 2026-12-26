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

### Requirement: 相对时间配置解析边界与默认值

`RELATIVE_TIME_FILTER` 配置解析 MUST 与前端默认及安全 no-op 契约一致：`anchor` 缺省/Null 视为 `now`，仅接受 `now`/`latest`，其它值不过滤任何行；`unit` 缺省/Null 视为 `hours`，仅接受 `minutes`/`hours`/`days`，其它值不过滤任何行；`value` 缺省/Null 视为 `1`，必须是有限正数（0、负数、abc、nan、inf、bool 均不过滤任何行）；单位换算结果非有限或超出毫秒范围不过滤任何行。

#### Scenario: 非法 unit/value/anchor 一律 no-op

- **WHEN** 配置为 `{unit:"weeks",value:"2"}`、`{unit:"HOURS",value:"2"}`、`{unit:"",value:"2"}`、`{unit:"hours",value:"0"}`、`{unit:"hours",value:"-1"}`、`{unit:"hours",value:"abc"}`、`{unit:"hours",value:"nan"}`、`{unit:"hours",value:"inf"}` 或 `{unit:"hours",value:"2",anchor:"weeks"}` 之一
- **THEN** 所有日志行保持可见（不过滤任何行）

#### Scenario: 缺省字段使用默认值

- **WHEN** 配置为 `{anchor:"latest"}`（缺省 value=1、unit=hours）且文件最新时间戳 10:00、另一行 08:30
- **THEN** 只保留 10:00 行（最近 1 小时），08:30 行隐藏

#### Scenario: exclude_older=false 保留全部行

- **WHEN** 配置 `{unit:"hours",value:"1",anchor:"now",exclude_older:false}`
- **THEN** 早于 cutoff 的行、新于 cutoff 的行与缺失时间戳的行全部保留
