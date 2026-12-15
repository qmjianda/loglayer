# relative-time-exclude-older Specification

## Purpose

相对时间过滤的 `exclude_older` 开关控制旧行：true 时排除早于 cutoff 与无法解析时间戳的行；false 时保留旧行与缺失时间戳行；非法配置仍整体 no-op，cutoff 计算语义不变。

## Requirements

### Requirement: 排除更早日志开关控制旧行

`RELATIVE_TIME_FILTER` SHALL 在 `exclude_older=True` 时排除早于 cutoff 的行与无法解析时间戳的行；`exclude_older=False` 时 MUST 保留早于 cutoff 的行，并保留无法解析时间戳的行。合法配置与 cutoff 计算语义不变。

#### Scenario: 开启排除

- **WHEN** cutoff 为 2024-06-01，exclude_older=true
- **THEN** 2023 年行与无时间戳行被排除，2024-06-02 行保留

#### Scenario: 关闭排除

- **WHEN** 同一 cutoff，exclude_older=false
- **THEN** 2023 年行、无时间戳行与 2024-06-02 行均保留

#### Scenario: 非法配置

- **WHEN** unit/value 非法
- **THEN** 无论 exclude_older 取值均不过滤
