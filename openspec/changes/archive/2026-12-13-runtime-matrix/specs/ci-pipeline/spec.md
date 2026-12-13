# ci-pipeline Delta

## ADDED Requirements

### Requirement: 运行时版本矩阵

CI SHALL 覆盖项目声明的运行时上限：后端在 Python 3.10 与 3.12 上运行单测/集成测试与 ruff；前端在 Node 20 与 22 上运行 tsc、单测与构建。本地默认 Node 版本 SHALL 由 `.nvmrc` 固定为 22。

#### Scenario: 后端 Python 矩阵

- **WHEN** CI 运行后端 job
- **THEN** 同一组 pytest（unit + integration）与 ruff 在 Python 3.10 和 3.12 上分别执行
- **AND** 任一版本失败时 CI 为红

#### Scenario: 前端 Node 矩阵

- **WHEN** CI 运行前端 job
- **THEN** 同一组 tsc、vitest 与 build 在 Node 20 和 22 上分别执行
- **AND** 任一版本失败时 CI 为红

#### Scenario: 本地 Node 版本固定

- **WHEN** 开发者使用 `.nvmrc` 切换本地 Node
- **THEN** 默认使用 Node 22
- **AND** 与 CI 的 Node 22 矩阵一致

#### Scenario: 发布兼容性不变

- **WHEN** CI 构建 wheel / manylinux / 离线包
- **THEN** 这些 job 仍使用 Python 3.10 与 Node 20
- **AND** 发布产物与本次变更前一致
