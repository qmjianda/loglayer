# performance-guardrails Specification

## Purpose
TBD - created by archiving change perf-guardrails. Update Purpose after archive.

## Requirements

### Requirement: watch 增量读取范围护栏

系统 SHALL 提供确定性测试，证明 `BoundedInput` 在增量分析时只读取 `[start, end)` 区间，不读取已确认完整的历史行。护栏 MUST 使用计数句柄，不依赖 wall-clock 或大文件。

#### Scenario: 增量输入只读新增区间

- **WHEN** 以 `start=3, end=9` 构造 `BoundedInput` 并消费其输出
- **THEN** 输出等于底层数据的 `[3, 9)` 切片
- **AND** 所有底层 `read` 调用的起点 ≥3、终点 ≤9
- **AND** 不读取 `[0, 3)` 的历史内容

### Requirement: 时间索引复用护栏

系统 SHALL 提供确定性测试，证明同一时间索引缓存下，第二次查询复用已有索引：不重建索引，只扫描与查询范围重叠的候选块，不重新扫描全文件。护栏 MUST 使用计数 reader 与计数 build，不依赖 wall-clock。

#### Scenario: 第二次查询不重建索引

- **WHEN** 相同 pattern/format 的时间图层以不同 start/end 连续查询两次，共享同一缓存
- **THEN** 第一次查询读取全文件并建立索引
- **AND** 第二次查询不调用 `TimeRangeIndex.build`
- **AND** 第二次查询新增的 `read_line` 调用不超过一个块（1024 行），远小于文件总行数

### Requirement: CI 快速性能护栏

CI SHALL 在完整后端测试之前先运行确定性性能护栏，目标耗时 <5s；任一条护栏失败时 CI 为红。

#### Scenario: 护栏先于全量测试运行

- **WHEN** CI 运行后端 job
- **THEN** 先执行 `tests/unit/test_perf_guardrails.py`
- **AND** 该步骤失败时不继续执行后续后端测试
