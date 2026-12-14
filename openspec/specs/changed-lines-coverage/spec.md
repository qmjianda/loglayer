# changed-lines-coverage Specification

## Purpose
TBD - created by archiving change changed-lines-coverage. Update Purpose after archive.

## Requirements

### Requirement: 改动行覆盖率报告

项目 SHALL 提供 `npm run coverage` 产出 `coverage/lcov.info`，覆盖 `frontend/src` 下全部源码（含未被测试导入的文件）。

#### Scenario: 生成报告

- **WHEN** 执行 `npm run coverage`
- **THEN** 生成 `coverage/lcov.info`
- **AND** 未被任何测试导入的源码也以 0 覆盖出现在报告中

### Requirement: 改动行 70% 门槛

`npm run coverage:changed` SHALL 将 lcov 路径归一化为仓库相对路径，并与 diff base 比较；改动行覆盖率低于 70% 时 MUST 退出非 0。

#### Scenario: 已覆盖改动

- **WHEN** 改动行在测试中被执行
- **THEN** `coverage:changed` 通过（退出码 0）

#### Scenario: 未覆盖改动

- **WHEN** 改动行未被测试执行
- **THEN** `coverage:changed` 退出码非 0
- **AND** diff-cover 输出缺失行号

#### Scenario: 无源码改动

- **WHEN** diff 只包含文档或配置
- **THEN** 门槛不误报（0 行改动可通过）

### Requirement: CI PR 覆盖率门禁

CI SHALL 在 pull_request 上运行 coverage job，使用 `fetch-depth: 0` 获取 base 分支，并以 `COVERAGE_BASE=origin/<base_ref>` 执行 `coverage:changed`；默认 `npm test` 不启用 coverage。

#### Scenario: PR 门禁

- **WHEN** 提交 pull request
- **THEN** coverage job 检出完整历史并运行 `npm run coverage:changed`
- **AND** 失败时阻止合入
