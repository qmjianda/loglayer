# Proposal

## Why

当前 PyPI 上的 `loglayer` 仍停留在 0.5.0（旧 Python/FastAPI 实现），0.5.1 原生 Rust 单二进制只发布在 GitHub Release 与 Docker，`pip install -U loglayer` 无法更新到当前版本。

旧版分发包采用「平台专用 wheel 内置原生二进制」模式（Linux 内置静态 musl `rg`、Windows 内置 `rg.exe`）。0.5.1 只需把该模式沿用为：每个受支持平台的 wheel 内置 `loglayer` 单二进制，Python 仅做启动器。这样 `pip install -U loglayer` 可离线运行，且后续新增功能只需按平台产出新二进制并由发布流水线重新生成 wheel，启动器本身不需要随功能变化。

## What Changes

- 新增纯 Python 启动器包（`python/loglayer`）：定位同包内置的可执行文件（Linux `loglayer`、Windows `loglayer.exe`），透传参数并保持退出码/信号语义；`LOGLAYER_BIN` 可覆盖本地调试/离线绕过。
- 新增根 `pyproject.toml`：包名 `loglayer`，动态版本来自 `python/loglayer/__init__.py`，零运行时依赖，console script `loglayer = loglayer.cli:main`。
- 版本同步：`tools/release.py` 纳入 `python/loglayer/__init__.py`，继续一次同步/校验。
- 构建脚本 `tools/build_pip_wheel.py`：读取对应平台 release 二进制（可用构建参数指定），组装并打出平台 wheel：
  - Linux x86_64：`py3-none-manylinux_2_17_x86_64`（发布流水线用 `x86_64-unknown-linux-musl` 静态构建保证兼容）
  - Windows x64：`py3-none-win_amd64`
  - 不构建 sdist（与旧分发一致）。
- `release.yml`：Linux 构建改为 musl 静态二进制；新增 wheel 构建 job；`pypi-package` 产出 wheel 并通过 `pypa/gh-action-pypi-publish` 发布到 PyPI（environment `pypi`，支持 tag 自动发布与 `workflow_dispatch` 手动回填）；`SHA256SUMS` 同步上传到 GitHub Release。
- `ci.yml` / `scripts/verify.sh`：加入启动器单测、wheel 构建与安装冒烟。
- 文档更新：README/DEPLOY/AGENTS 增加 pip 安装与平台 wheel 说明。

## Capabilities

### New Capabilities

- `pip-distribution`：平台 wheel 内置原生二进制、零依赖启动器、版本同步、发布与安装冒烟。

## Impact

- 新增：`pyproject.toml`、`python/loglayer/`、`python/tests/`、`tools/build_pip_wheel.py`
- 修改：`tools/release.py`、`.github/workflows/release.yml`、`.github/workflows/ci.yml`、`scripts/verify.sh`、README.md、DEPLOY.md、AGENTS.md
- 不修改版本号、不实现团队功能。
