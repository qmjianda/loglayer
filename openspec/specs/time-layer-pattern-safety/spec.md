# time-layer-pattern-safety Specification

## Purpose

自定义时间范围正则无论是否包含捕获组都能安全提取时间戳：有捕获组使用 group(1)，无捕获组使用整个匹配 group(0)；逐行过滤与时间索引预过滤结果一致且不抛错。

## Requirements

### Requirement: 时间正则无捕获组时使用整个匹配

`TIME_RANGE` 图层与时间索引 SHALL 在有捕获组时使用 group(1)、无捕获组时使用 group(0) 作为时间戳文本；两种路径结果 MUST 一致，且 MUST NOT 抛错。有捕获组时行为保持不变。

#### Scenario: 无捕获组逐行过滤

- **WHEN** 正则为 `\d{4}-\d{2}-\d{2}`、格式 `%Y-%m-%d`、范围 2025 年
- **THEN** `2025-06-01` 行保留，`2024-12-31` 行排除，且不抛 `IndexError`

#### Scenario: 无捕获组预过滤

- **WHEN** 同一图层经 PipelineWorker 执行并启用时间索引
- **THEN** 可见行与逐行过滤一致，不出现空结果

#### Scenario: 有捕获组保持原语义

- **WHEN** 正则 `^(\d{4}-\d{2}-\d{2}\s+\d{2}:\d{2}:\d{2})`
- **THEN** 继续使用 group(1) 解析
