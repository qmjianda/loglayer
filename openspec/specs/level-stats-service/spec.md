# level-stats-service Specification

## Purpose
TBD - created by archiving change level-stats-service. Update Purpose after archive.

## Requirements

### Requirement: LevelStatsService 拥有文件级统计缓存

文件级日志级别统计 SHALL 由 `LevelStatsService` 统一管理缓存、LRU、在途去重、失效代际与诊断计数；`FileBridge` MUST 只做委托，不得再持有统计缓存状态。

#### Scenario: 缓存命中

- **WHEN** 同一路径、大小、mtime 连续请求统计
- **THEN** 第二次 MUST 命中缓存且不执行 rg 扫描
- **AND** `snapshot()` 的 hit/miss/entries 反映实际命中情况

#### Scenario: 并发去重

- **WHEN** 同一文件 5 个并发统计请求
- **THEN** 只允许执行一次扫描
- **AND** 所有请求返回一致结果

#### Scenario: 失效后不回写

- **WHEN** 扫描进行中调用 `invalidate` 或 `clear`
- **THEN** 该次扫描结果 MUST NOT 写回缓存
- **AND** 在途等待者不得获得过期结果

#### Scenario: 追加合并

- **WHEN** 已发布统计的文件发生追加，且旧大小与 latest 匹配
- **THEN** `append` MUST 只解析新增字节并合并计数
- **AND** 不执行全量扫描

#### Scenario: 失效后追加不复活

- **WHEN** `invalidate(file_path)` 之后调用 `append`
- **THEN** `append` MUST 返回 False
- **AND** 缓存中不得出现该文件的旧统计

### Requirement: 图层以能力方法暴露统计条件

图层 SHALL 通过 `stats_query()` 返回自身统计条件或 `None`；`StatsWorker` MUST NOT 使用 `layer.__class__.__name__` 识别图层类型。

#### Scenario: 过滤层子类参与统计

- **WHEN** 插件或子类继承 `NativeFilterLayer` 并带有 query
- **THEN** `StatsWorker` MUST 统计该图层
- **AND** 后续渲染层统计 MUST 以该图层为父过滤条件

#### Scenario: 等级图层子类

- **WHEN** 插件或子类继承 `LevelLayer` 并配置 levels
- **THEN** `stats_query()` MUST 返回等级 OR 正则
- **AND** 统计计数与内置 `LevelLayer` 一致

#### Scenario: 旧式图层兼容

- **WHEN** 图层对象没有 `stats_query()`，但带有 `query` 或 `levels`
- **THEN** `StatsWorker` MUST 按属性生成统计条件
- **AND** 类型为 FILTER/LEVEL 的旧对象仍可作为父过滤条件

#### Scenario: 渲染层统计

- **WHEN** 渲染层带有 query
- **THEN** 它 MUST 产生自身统计
- **AND** MUST NOT 成为后续图层的父过滤条件
