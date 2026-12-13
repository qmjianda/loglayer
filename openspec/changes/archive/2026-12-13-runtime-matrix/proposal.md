# Proposal

## Why

项目声明支持 Python 3.10–3.12 与 Node `>=18`，但 CI 只在 Python 3.10 / Node 20 上验证；本地 Vitest 4 的 engines 实际要求 `^20 || ^22 || >=24`。上限版本（Python 3.12、Node 22）从未在 CI 跑过，声明与验证脱节。

## What Changes

- 新增 `.nvmrc`，本地默认 Node 22。
- CI 后端 job 改为 Python `3.10` / `3.12` 矩阵。
- CI 前端 job 改为 Node `20` / `22` 矩阵。
- `package` / `manylinux` / `offline` 仍使用 Python 3.10 + Node 20，保持发布兼容性验证不变。
- 暂不收紧 `package.json` 的 `engines` 与 `pyproject.toml` 的 `requires-python`；先让矩阵全绿。
- 新增 `tests/unit/test_ci_runtime_matrix.py`，把 CI 矩阵与 `.nvmrc` 作为配置契约验证。

## Capabilities

### New Capabilities

（无）

### Modified Capabilities

- `ci-pipeline`: 新增“运行时版本矩阵”要求。

## Impact

- `.github/workflows/ci.yml`
- 新增 `.nvmrc`
- 新增 `tests/unit/test_ci_runtime_matrix.py`
- 不改变运行时行为与发布产物
