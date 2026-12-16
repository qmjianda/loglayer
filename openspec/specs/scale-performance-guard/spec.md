# scale-performance-guard Specification

## Purpose
提供 128–200MB 确定性规模性能/内存护栏（行索引、搜索、时间索引构建/查询、峰值 RSS），输出 JSON 并按预算失败，已接入常规 CI（128MB）。

## Requirements

### Requirement: 中等规模确定性性能护栏

`tests/benchmarks/benchmark_scale_guard.py` SHALL 确定性生成指定大小（默认 200MB，CI 用 128MB）日志，测量行索引、正则搜索、时间索引构建与时间查询耗时及进程峰值 RSS，输出 JSON 结果并按预算返回非 0 退出码。

#### Scenario: 128MB CI 规模基准通过

- **WHEN** 运行 `python tests/benchmarks/benchmark_scale_guard.py --size-mb 128`
- **THEN** 输出含尺寸、行数、匹配数、各阶段耗时与 peak_rss_mb 的 JSON
- **AND** 所有指标在默认预算内时退出码为 0

#### Scenario: 超预算回归

- **WHEN** 任一耗时或峰值内存超过阈值
- **THEN** `evaluate_thresholds` 返回对应失败消息且脚本退出码非 0

#### Scenario: 常规 CI 执行规模护栏

- **WHEN** 常规 CI backend job 运行
- **THEN** 在单元/集成测试前执行 `benchmark_scale_guard.py --size-mb 128`
