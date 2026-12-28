# pip-distribution Specification

## Purpose
TBD - created by archiving change add-pip-platform-wheels. Update Purpose after archive.

## Requirements

### Requirement: 平台 wheel 内置原生可执行文件

PyPI 分发包 MUST 为每个受支持平台提供一个平台 wheel，wheel 内 MUST 内置对应平台的 LogLayer 原生可执行文件（Linux x86_64 使用 musl 静态构建并标记 `manylinux_2_17_x86_64`；Windows x64 标记 `win_amd64`），且 Python 包 MUST NOT 依赖外部网络下载可执行文件、MUST NOT 依赖任何第三方 Python 运行时包。

#### Scenario: Linux wheel 安装后直接启动

- **WHEN** 在 Linux x86_64 安装 `loglayer-<version>-py3-none-manylinux_2_17_x86_64.whl` 并执行 `loglayer --version`
- **THEN** 启动 wheel 内置的可执行文件并输出与包版本一致的版本号
- **AND** 不需要访问网络

#### Scenario: Windows wheel 安装后直接启动

- **WHEN** 在 Windows x64 安装 `loglayer-<version>-py3-none-win_amd64.whl` 并执行 `loglayer --version`
- **THEN** 启动 wheel 内置的 `loglayer.exe` 并输出与包版本一致的版本号

#### Scenario: 平台不匹配时拒绝安装

- **WHEN** 用户在不支持的平台（如 macOS/arm64 或未构建的目标）执行 `pip install loglayer`
- **THEN** pip 因无匹配平台 wheel 而拒绝安装，不会安装不可运行的包

### Requirement: 启动器行为与 CLI 透传

`loglayer` console script MUST 透传全部参数给内置原生二进制并保持其退出码与信号语义；在 POSIX 上 MUST 使用 `exec` 替换进程；当设置 `LOGLAYER_BIN` 时 MUST 优先执行该路径（用于本地开发/离线替代）；当内置二进制缺失或不可执行时 MUST 输出可读错误并以非 0 退出。

#### Scenario: 参数透传与退出码

- **WHEN** 用户执行 `loglayer --port 12345 path/to/log`
- **THEN** 内置二进制收到完全相同的参数
- **AND** 启动器进程的退出码与二进制退出码一致

#### Scenario: LOGLAYER_BIN 覆盖

- **WHEN** 设置 `LOGLAYER_BIN=/path/to/local/loglayer` 并运行 `loglayer --version`
- **THEN** 直接执行该路径而忽略包内二进制

### Requirement: 版本同步与发布

`python/loglayer/__init__.py` 的 `__version__` MUST 与 `package.json`、`package-lock.json`、`Cargo.toml`、`Cargo.lock`、README badge、AGENTS 当前版本保持一致，并由 `python3 tools/release.py --version X.Y.Z` 一次同步；发布 tag `v*` 时 release workflow MUST 同时构建 Linux/Windows 原生二进制与两个平台 wheel，把 `SHA256SUMS` 与原生二进制上传到 GitHub Release，并通过 PyPI trusted publishing 发布平台 wheel；工作流 MUST 支持 `workflow_dispatch` 手动回填发布已发布版本的 wheel。

#### Scenario: 版本同步校验

- **WHEN** 执行 `python3 tools/release.py --check`
- **THEN** 校验包含 `python/loglayer/__init__.py` 在内的全部版本来源一致

#### Scenario: tag 触发发布

- **WHEN** 推送 tag `vX.Y.Z`
- **THEN** GitHub Release 包含 Linux/Windows 可执行文件与 `SHA256SUMS`
- **AND** PyPI 收到匹配 `X.Y.Z` 的两个平台 wheel

#### Scenario: 构建 args 指定二进制

- **WHEN** 运行 `python3 tools/build_pip_wheel.py --platform linux --binary path/to/loglayer --outdir dist_pypi`
- **THEN** 生成 `loglayer-X.Y.Z-py3-none-manylinux_2_17_x86_64.whl`
- **AND** wheel 内含 `loglayer/_bin/loglayer`（可执行权限）与启动器模块

### Requirement: 版本号来源同步

现有 `tools/release.py` 同步与校验范围 MUST 增加 `python/loglayer/__init__.py`。

#### Scenario: release.py 同步 Python 包版本

- **WHEN** 执行 `python3 tools/release.py --version 0.5.2 --dry-run`
- **THEN** 输出中包含 `python/loglayer/__init__.py`

### Requirement: Python 3.6 兼容的最小启动器

PyPI 平台 wheel 的 `Requires-Python` MUST 声明 `>=3.6`；启动器源码 MUST 能被 Python 3.6 解析、导入并执行，且 MUST NOT 依赖第三方包或 Python 3.7+ 特性。CI MUST 在 Python 3.6 环境验证启动器导入与执行。

#### Scenario: Python 3.6 导入与参数透传

- **WHEN** 在 Python 3.6（如 CentOS 7 EPEL python36 / `python:3.6-slim`）设置 `PYTHONPATH=python` 并执行 `python -m loglayer --version`
- **THEN** 启动器成功导入并执行，不因语法或类型注解报错

#### Scenario: wheel 元数据允许 Python 3.6

- **WHEN** 检查构建出的平台 wheel 的 METADATA
- **THEN** `Requires-Python` 为 `>=3.6`

#### Scenario: 平台二进制与启动器行为不变

- **WHEN** 在 Python 3.6 导入 `loglayer.cli`
- **THEN** Linux x86_64 / Windows x64 平台映射与日志/退出码行为保持不变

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
