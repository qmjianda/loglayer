# code-quality-gates Delta

## ADDED Requirements

### Requirement: 前端测试反馈时间

前端 `npm test` SHALL 使用环境感知的 worker 数：CI 固定 4；本地为 `min(12, max(4, availableParallelism()))`。完整测试套件 MUST 在新并发下全绿，同机参考目标 ≤180s。

#### Scenario: CI 并发保持稳定

- **WHEN** `CI` 环境变量存在
- **THEN** `maxWorkers` 为 4
- **AND** 与变更前 CI 并发策略一致

#### Scenario: 本地高核机器提速

- **WHEN** 非 CI 且 `availableParallelism()` ≥ 12
- **THEN** `maxWorkers` 为 12
- **AND** 完整 67 文件 / 360 用例全绿

#### Scenario: 低核机器保底

- **WHEN** 非 CI 且可用 CPU 少于 4
- **THEN** `maxWorkers` 仍为 4
- **AND** 不因 worker 过少降低现有并发

#### Scenario: 参考机器耗时目标

- **WHEN** 在 16 核 WSL、11GB 内存的参考环境运行 `npm test`
- **THEN** 完整套件耗时 ≤180s
- **AND** 360 个测试全部通过
