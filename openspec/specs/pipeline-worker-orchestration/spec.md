# pipeline-worker-orchestration Specification

## Purpose
TBD - created by archiving change pipeline-worker-decomposition. Update Purpose after archive.

## Requirements

### Requirement: PipelineWorker 编排拆分

`PipelineWorker.run` SHALL 只负责流程编排；搜索、预过滤、命令链构建、逐行消费与进程收尾 MUST 由独立方法承载。行为（可见行、搜索匹配、计时、取消、错误）MUST 与拆分前一致。

#### Scenario: 结果与拆分前一致

- **WHEN** 运行 native/logic/time/search 任意组合
- **THEN** 可见行与搜索匹配结果与拆分前一致
- **AND** `filter_ms`/`search_ms`/`prefilter_ms`/`total_ms` 仍被填充

#### Scenario: 取消后无存活进程

- **WHEN** 管线在消费或预过滤阶段被取消
- **THEN** `RgProcessChain` 终止并回收所有进程
- **AND** 不 emit 错误或残留结果

#### Scenario: 同步执行辅助

- **WHEN** 调用 `run_sync()`
- **THEN** 返回 `(visible_indices, search_matches)`
- **AND** 出错时抛出包含 worker error 的 `OSError`
- **AND** watch 增量/全量分析复用该辅助，不再复制连接/收集样板

#### Scenario: 复杂度受控

- **WHEN** 对 `PipelineWorker.run` 运行 C901
- **THEN** 复杂度低于 15
