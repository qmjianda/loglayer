# Proposal

## Why

前端测试已有 406 例，但没有覆盖率报告或门槛：新增/修改代码即使完全没有测试也可能合入。I5 要求“先出覆盖率报告，再对改动行设 70% 门槛”。

## What Changes

- 引入 Vitest v8 coverage（`@vitest/coverage-v8`），每次 `npm run coverage` 产出 `coverage/lcov.info`。
- 新增 `scripts/check-changed-coverage.mjs`：
  - 将 lcov 的 `SF:src/...` 归一化为仓库相对路径 `frontend/src/...`；
  - 选择 diff base（`COVERAGE_BASE` → `origin/main` → `main` → `HEAD~1`）；
  - 调用成熟工具 `diff-cover --fail-under 70`。
- `package.json` 增加 `coverage` / `coverage:changed` 脚本。
- `pyproject.toml` dev extras 与 `constraints.txt` 增加 `diff-cover` 及其传递依赖。
- CI 增加 PR 专用 coverage job（Node 22、`fetch-depth: 0`、`COVERAGE_BASE=origin/<base_ref>`）。
- 新增配置契约测试，防止脚本/CI/依赖漂移。

## Capabilities

### New Capabilities

- `changed-lines-coverage`: 改动行覆盖率的产出、路径归一化、基线与 70% 门槛契约。

### Modified Capabilities

（无）

## Impact

- `package.json` / `package-lock.json`
- `vite.config.ts`
- `scripts/check-changed-coverage.mjs`（新增）
- `pyproject.toml` / `constraints.txt`
- `.github/workflows/ci.yml`
- `.gitignore`
- `tests/unit/test_coverage_gate.py`（新增）
