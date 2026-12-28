# Spec Delta

## ADDED Requirements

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
