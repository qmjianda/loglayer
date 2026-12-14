# Design

## Decisions

1. **覆盖率工具**
   - Vitest 原生 v8 provider；`all: true`，未导入的源码也进入报告，避免“改动文件无测试 → 无覆盖信息 → 跳过门槛”。
   - 报告 `coverage/lcov.info`（仓库根目录，gitignored）。

2. **路径归一化**
   - Vitest root 为 `frontend`，lcov `SF:` 为 `src/...`；git diff 为 `frontend/src/...`。
   - `scripts/check-changed-coverage.mjs` 将 `SF:src/` 改写为 `SF:frontend/src/`，再交给 diff-cover。

3. **diff 基线**
   - 优先 `COVERAGE_BASE`；否则 `origin/main` → `main` → `HEAD~1`。
   - CI PR job 设置 `COVERAGE_BASE=origin/${{ github.base_ref }}`，checkout `fetch-depth: 0`。

4. **门槛**
   - `diff-cover --fail-under 70`；仅统计前端源码（lcov 只包含 `frontend/src`）。
   - 无源码行变化的 PR（文档/配置）由 diff-cover 判定 0 行并通过。

5. **依赖**
   - `diff-cover==10.6.0` 固定到 dev extras 与 constraints；传递依赖 `chardet/Jinja2/MarkupSafe` 一并固定。

## Test Strategy

- `tests/unit/test_coverage_gate.py`：脚本、vite coverage 配置、依赖、CI job、路径归一化契约。
- 手动验收：
  - 对已覆盖源码行制造临时改动 → `npm run coverage:changed` 通过；
  - 对未覆盖源码行制造临时改动 → 命令退出非 0；
  - 还原临时改动。
- `npm test` / `pytest` / `npm run build` 回归。

## Risks / Trade-offs

- 全量 coverage 会拖慢测试；仅在 `coverage`/`coverage:changed` 与 PR CI job 执行，不影响默认 `npm test`。
- 改动行 70% 是渐进门槛；存量低覆盖文件未被改动时不惩罚。
