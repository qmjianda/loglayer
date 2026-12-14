# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `tests/unit/test_coverage_gate.py`：脚本/配置/依赖/CI 契约。
- [x] 1.2 运行测试确认失败（红 4/5）。

## 2. 实现

- [x] 2.1 `vite.config.ts` 增加 v8 coverage（all=true，lcov 到 `coverage/`）。
- [x] 2.2 新增 `scripts/check-changed-coverage.mjs`（路径归一化 + base 选择 + diff-cover）。
- [x] 2.3 `package.json` 增加 `coverage` / `coverage:changed`；`.gitignore` 忽略 `coverage/`。
- [x] 2.4 `pyproject.toml` + `constraints.txt` 增加 diff-cover 及传递依赖。
- [x] 2.5 CI 增加 PR coverage job。

## 3. 验证

- [x] 3.1 配置契约 12 passed（含 constraints/CI 矩阵）
- [x] 3.2 `npm run coverage` 生成 lcov（lines 46.63%，166s）
- [x] 3.3 已覆盖行改动 → 100%，退出 0
- [x] 3.4 未覆盖行改动 → 0%，退出 1；已还原
- [x] 3.5 `pytest -q` 326 passed；`npm test` 406 passed；ruff/tsc/lint/format

## 4. 收尾

- [x] 4.1 `openspec-cn validate changed-lines-coverage --strict`
- [x] 4.2 归档变更
