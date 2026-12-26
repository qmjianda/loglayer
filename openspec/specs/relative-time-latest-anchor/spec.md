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

### Requirement: 最大时间戳缓存复用与增量延续

`SourceFile` MUST 按源版本缓存全文件最大可解析时间戳；同一版本内重复查询与重复构造 `anchor=latest` 相对时间条件 MUST 复用缓存而不再全量逐行解码解析。增量追加新版本时，若旧版本已建立缓存，MUST 以旧最大值为种子仅扫描新增后缀行（`touched_last_line` 时从旧末行开始）更新缓存；编码切换与 cutoff 视图 MUST 重新按新内容/前缀计算。`anchor=latest` 的计划 MUST 在同一源版本内允许计划缓存命中；`anchor=now`/缺省 MUST 不进入计划缓存。

#### Scenario: 同版本重复视图命中计划缓存

- **WHEN** 对同一已打开文件连续两次应用相同的 `RELATIVE_TIME_FILTER anchor=latest` 视图
- **THEN** 第二次直接复用计划缓存（诊断 `pipeline.computed` 不增加、`memory_hit` 增加 1）
- **AND** 过滤结果按最新时间戳 cutoff 正确（旧行隐藏、最新行可见）

#### Scenario: 增量追加延续最大时间戳缓存

- **WHEN** 已缓存最大时间戳 11:00 的文件追加/补全末行写入 12:30，再追加更早的 08:00 行
- **THEN** 新版本最大时间戳分别更新为 12:30 并保持 12:30
- **AND** 不丢失旧前缀中的最大值

#### Scenario: cutoff 与编码切换重新计算

- **WHEN** 对同一文件创建只包含首行的 cutoff 视图或切换编码后重新索引
- **THEN** 最大时间戳只基于该视图/新编码内容计算（不错误复用完整文件旧缓存）

#### Scenario: anchor=now 不被计划缓存

- **WHEN** 相对时间过滤缺省或 `anchor=now`
- **THEN** `layers_allow_cache` 返回 false，不缓存随时间变化的 cutoff 结果
- **AND** `anchor=latest` 返回 true
