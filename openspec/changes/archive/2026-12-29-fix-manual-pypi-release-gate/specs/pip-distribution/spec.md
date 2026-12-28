# Spec Delta

## ADDED Requirements

### Requirement: PyPI 发布必须经用户明确同意

Python/PyPI 版本发布 MUST 仅在用户明确同意后进行；tag `v*` 发布流水线 MUST NOT 自动构建或上传 PyPI wheel，仅发布 GitHub Release（Linux/Windows 原生二进制与 `SHA256SUMS`）及 Docker 镜像。获得同意后，通过 `workflow_dispatch` 且 `publish_pypi=true` 手动触发平台 wheel 构建并发布到 PyPI。

#### Scenario: tag 发布不触发 PyPI

- **WHEN** 推送 tag `vX.Y.Z`
- **THEN** release workflow 只产出 GitHub Release 资产与 Docker 镜像
- **AND** `python-wheel` 与 `publish-pypi` job 被跳过，不向 PyPI 上传任何文件

#### Scenario: 获得同意后手动发布 PyPI

- **WHEN** 用户明确同意发布 Python 版本后，维护者以 `workflow_dispatch` 且 `publish_pypi=true` 触发 release workflow
- **THEN** 构建平台 wheel 并通过 trusted publishing 发布到 PyPI
- **AND** 不创建新的 GitHub Release 或推送 Docker 镜像

### Requirement: 发布纪律写入开发者指南

`AGENTS.md` MUST 记录：未经用户明确同意不得发布 Python/PyPI 版本；tag 默认只发布 GitHub Release（若未获同意不发布 PyPI）。

#### Scenario: 文档纪律可查

- **WHEN** 检查 `AGENTS.md` 发布章节
- **THEN** 明确写有「仅用户同意后发布 Python/PyPI 版本；否则只发布 Release」
