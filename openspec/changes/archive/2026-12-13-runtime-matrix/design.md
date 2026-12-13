# Design

## Context

`ci.yml` 目前是单版本 job：后端 Python 3.10，前端 Node 20。`package`/`manylinux`/`offline` 也依赖 3.10/20。项目声明 Python 3.10–3.12、Node >=18，但 Vitest 4 实际要求 Node 20/22/24。

## Decisions

1. **后端与前端使用矩阵，而不是新增重复 job**
   - `backend.strategy.matrix.python-version: ['3.10', '3.12']`。
   - `frontend.strategy.matrix.node-version: ['20', '22']`。
   - 矩阵 job 并行执行；`needs: [backend, frontend]` 仍等待所有矩阵腿通过。
   - 不新增 job 名称依赖，减少 `docker`/`package` 的改动。

2. **`.nvmrc` 固定 22**
   - 本地默认使用 Node 22；与 CI 上限一致。
   - 不修改 `package.json` 的 `engines`，避免在矩阵验证前提前收紧。

3. **发布 job 保持 3.10/20**
   - `package`、`manylinux`、`offline` 不变；发布兼容性仍按旧基线验证。
   - 后续若要升级发布基线，单独变更。

4. **配置契约测试**
   - `tests/unit/test_ci_runtime_matrix.py` 读取 `.github/workflows/ci.yml` 与 `.nvmrc`，断言矩阵包含 3.12/22、发布 job 仍为 3.10/20。
   - 不依赖 PyYAML；用文本断言，避免新增测试依赖。

## Test Strategy

- 新增配置契约测试（先红后绿）。
- 本地无法完整模拟 GitHub Actions；以 YAML 文本断言 + 现有 pytest 回归为准。
- 推送后观察 CI 矩阵是否全绿（用户侧验证）。

## Risks / Trade-offs

- **CI 时间/额度**：矩阵使后端/前端各多一条腿；并行执行，墙钟时间基本不变，但 runner 分钟增加。
- **Python 3.12 / Node 22 兼容性**：可能暴露依赖问题；本变更不升级依赖，失败则先修复兼容性再收紧声明。
- **文本断言脆弱**：CI 格式变化会导致测试失败；这是有意的配置契约，改动 CI 时需同步测试。
