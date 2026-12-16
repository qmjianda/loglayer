# relative-time-latest-anchor Specification

## Purpose
相对时间过滤支持 `anchor=now`（当前时间，默认）与 `anchor=latest`（日志最大时间戳）两种基准；非法/无时间戳安全 no-op，缓存可跨调用复用并随追加增量更新，前端校验与过滤条摘要同步。

## Requirements

### Requirement: 相对时间过滤支持时间基准选择

`RELATIVE_TIME_FILTER` SHALL 支持 `anchor` 配置：缺省或 `now` 以当前时间为基准；`latest` 以日志文件中最大可解析时间戳为基准；其它值 MUST 视为非法配置整体 no-op。截止时间均为 `基准 - N 单位`，合法配置的边界比较与 `exclude_older` 语义不变。

#### Scenario: 当前时间基准兼容

- **WHEN** 未配置 `anchor` 或 `anchor=now`
- **THEN** cutoff 为当前时间减去 N 单位，行为与现有版本一致

#### Scenario: 最新日志时间基准

- **WHEN** `anchor=latest`，文件中时间戳乱序且最新时间戳出现在非最后一行
- **THEN** 以该最大时间戳减去 N 单位为 cutoff；不早于 cutoff 的行保留，旧行按 `exclude_older` 处理

#### Scenario: 无时间戳或非法基准

- **WHEN** `anchor=latest` 且没有可解析时间戳，或 `anchor` 为未知值
- **THEN** 不过滤任何行（no-op）

#### Scenario: 已有行之后追加日志

- **WHEN** `anchor=latest` 且缓存已记录旧行最新时间戳，文件追加了更晚的日志
- **THEN** 最大时间戳增量更新，cutoff 随最新日志时间推进

### Requirement: 前端校验与摘要反映时间基准

前端 SHALL 接受 `anchor` 为 `now`/`latest`（缺省按 `now`），未知值提示“时间基准无效”；过滤条对 `latest` 展示最新日志时间基准摘要。

#### Scenario: 校验未知基准

- **WHEN** `anchor=weeks`
- **THEN** 配置校验返回“时间基准无效”

#### Scenario: 最新日志摘要

- **WHEN** `anchor=latest`、单位小时、数值 3
- **THEN** 过滤条展示“最近 3 小时（最新日志）”
