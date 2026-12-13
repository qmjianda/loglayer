# documentation-accuracy Specification

## Purpose
TBD - created by archiving change docs-drift-correction. Update Purpose after archive.

## Requirements

### Requirement: 索引文档与实现/实测一致

`docs/INDEXING_OPTIMIZATION.md` SHALL 描述当前实际索引实现（单线程 `re.finditer` + `array('Q')`），性能数字 MUST 与 `docs/BENCHMARKS.md` 同 fixture 口径一致；未落地方案 MUST 标注为已否决并说明原因，不得作为当前推荐。

#### Scenario: 当前实现描述

- **WHEN** 阅读索引文档
- **THEN** 能看到 `IndexingWorker.run` 的单线程扫描方式与进度上报
- **AND** 不存在“当前 23s”或未引入的 multiprocessing 推荐代码

#### Scenario: 基线口径

- **WHEN** 文档引用 1.3GB / 22.9M 行性能
- **THEN** 数字 MUST 与 `docs/BENCHMARKS.md` 一致
- **AND** 给出复现命令

### Requirement: e2e 生命周期说明一致

`AGENTS.md` 对 e2e 服务复用的描述 MUST 前后一致：默认杀掉既有 12345/3000 进程并重启，`--reuse`/`LOGLAYER_E2E_REUSE=1` 才复用。

#### Scenario: 查找复用说明

- **WHEN** 在 `AGENTS.md` 搜索“复用”
- **THEN** 所有位置都表达“默认不复用、显式开关才复用”
- **AND** 不存在“e2e 会复用已在跑的实例”的绝对表述
