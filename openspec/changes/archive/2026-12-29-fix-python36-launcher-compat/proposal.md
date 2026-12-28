# Proposal

## Why

pip 启动器已经是纯标准库薄壳，但 `requires-python = ">=3.10"` 与 3.10 专属语法（`from __future__ import annotations`、PEP 585/604 注解）使 CentOS 7 等老系统（EPEL python36 / Python 3.6）无法安装或导入 wheel。

## What Changes

- 启动器代码改为 Python 3.6 可解析/可导入语法（移除 future annotations，使用 `typing.Optional/Mapping/Sequence`）。
- `pyproject.toml` 声明 `requires-python = ">=3.6"` 并补 3.6–3.9 分类器；仍只发布平台 wheel，不发布 sdist。
- 测试与 CI 增加 Python 3.6 语法/导入/执行看护（Docker `python:3.6-slim`）以及 `Requires-Python` 元数据断言。
- 文档注明 pip 启动器最低 Python 3.6，与 CentOS 7 EPEL python36 对齐。

## Capabilities

### Modified Capabilities

- `pip-distribution`：Python 启动器最低运行时版本降至 3.6，保持零依赖与相同 CLI 行为。

## Impact

- `python/loglayer/*.py`、`python/tests/test_cli.py`、`pyproject.toml`、`.github/workflows/ci.yml`、README/DEPLOY/AGENTS。
- 不改版本号、不发布新版本。
