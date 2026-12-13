# ci-pipeline Delta

## ADDED Requirements

### Requirement: Python 依赖约束锁定

仓库 SHALL 提供 `constraints.txt`，固定当前全绿环境的 runtime + dev 依赖闭包版本；CI 后端测试与 wheel 构建的 `pip install` MUST 使用 `-c constraints.txt`，避免同一 commit 因时间推移解析到不同依赖版本。

#### Scenario: CI 安装使用 constraints

- **WHEN** CI 后端或 package job 安装 `.[dev]`
- **THEN** 命令包含 `-c constraints.txt`
- **AND** 安装版本与 constraints 一致

#### Scenario: 直接依赖均被约束

- **WHEN** 读取 `constraints.txt`
- **THEN** `pyproject.toml` 的 runtime 与 dev 直接依赖均以 `name==version` 出现
- **AND** 传递依赖也被固定

#### Scenario: 月度刷新

- **WHEN** 维护者升级依赖并确认测试全绿
- **THEN** 重新生成 `constraints.txt`
- **AND** 不修改无关依赖的版本
