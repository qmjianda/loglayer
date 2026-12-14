# filter-bar-layer-coverage Specification

## Purpose

约定顶部过滤条覆盖所有生效的数据过滤图层（含 JSON 字段过滤与时间过滤），并为过滤条件展示可读摘要与一键选中/移除入口。

## Requirements

### Requirement: 过滤条覆盖所有生效的数据过滤图层

顶部过滤条 SHALL 展示当前启用的所有数据过滤图层（FILTER、JSON_FIELD、LEVEL、RANGE、TIME_RANGE、TIME_RANGE_FILTER、RELATIVE_TIME_FILTER、TRANSFORM）；渲染层与系统托管层（HIGHLIGHT、ROWTINT、BOOKMARK）及禁用图层 MUST NOT 显示。

#### Scenario: JSON 字段过滤可见

- **WHEN** 当前文件仅启用一个 JSON_FIELD 图层
- **THEN** 过滤条 MUST NOT 显示“无过滤条件”
- **AND** MUST 显示该 JSON 过滤图层摘要，并支持点击选中与一键移除

#### Scenario: 时间过滤图层可见

- **WHEN** 启用 TIME_RANGE_FILTER 或 RELATIVE_TIME_FILTER 图层
- **THEN** 过滤条 MUST 显示对应图层 chip
- **AND** 点击移除按钮 MUST 触发移除该图层的回调

#### Scenario: 渲染层与禁用层排除

- **WHEN** 图层为 HIGHLIGHT、ROWTINT、BOOKMARK、FOLDER 或 `enabled=false`
- **THEN** 过滤条 MUST NOT 将其列为过滤条件

### Requirement: 过滤条件摘要可读

过滤条 SHALL 为 JSON 字段过滤与时间过滤层生成可读摘要；缺少配置字段时安全回退为图层名称，不得抛错。

#### Scenario: JSON 字段摘要

- **WHEN** JSON_FIELD 配置 `field="user.name"`、`operator="equals"`、`value="alice"`
- **THEN** 摘要 MUST 包含 `user.name`、`=` 与 `alice`
- **WHEN** `operator="exists"` 且无 value
- **THEN** 摘要 MUST 包含字段名与“存在”

#### Scenario: 时间摘要

- **WHEN** TIME_RANGE_FILTER 配置 `start_time="2026-01-01T00:00:00"`、`end_time=""`
- **THEN** 摘要 MUST 显示起始时间并标明结束不限
- **WHEN** RELATIVE_TIME_FILTER 配置 `unit="hours"`、`value="3"`
- **THEN** 摘要 MUST 显示“最近 3 小时”

#### Scenario: 缺少配置降级

- **WHEN** 过滤图层缺少字段/起止/数值配置
- **THEN** 摘要回退为图层名称或仅展示已配置部分，不得抛错
