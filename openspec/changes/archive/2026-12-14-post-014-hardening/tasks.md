# Tasks

## 1. 验收测试（先红）

- [x] 1.1 更新 `tests/unit/test_ci_runtime_matrix.py`：断言前端矩阵为 Node 22/24、package/release 使用 Node 22、`.nvmrc` 为 22。
- [x] 1.2 同文件新增断言：存在独立 E2E workflow，包含 `pull_request`、`schedule`、`workflow_dispatch` 与 `npm run e2e`。
- [x] 1.3 新增文档契约测试：README/AGENTS 不出现 `does not automatically re-index`、`Node.js 18+`、`完整加载所有行`，并包含 `22.12`、增量刷新与 1.2s 描述。
- [x] 1.4 在 `useWorkspaceConfig.restore.test.ts` mock `showToast`，断言恢复失败时调用一次错误 toast、成功时不调用。
- [x] 1.5 运行新增/更新的测试，确认失败（红）。

## 2. 运行时与 CI 实现

- [x] 2.1 `package.json` engines 收紧为 `>=22.12.0`。
- [x] 2.2 `ci.yml` 前端矩阵改为 Node 22/24；coverage job 保持 Node 22。
- [x] 2.3 `ci.yml` / `release.yml` 的 Actions 升级到 Node 24 运行时版本（checkout v7、setup-node v7、setup-python v7、upload-artifact v7、download-artifact v8）。
- [x] 2.4 `ci.yml` / `release.yml` 的 package/release Node 改为 22；release 的 Docker/gh-release actions 升级到当前主版本。
- [x] 2.5 新增 `.github/workflows/e2e.yml`：PR + 每日定时 + 手动触发，安装 Playwright chromium 后运行 `npm run e2e`。
- [x] 2.6 运行 `npm audit fix`，确认 dev-only 告警清零且只改 lockfile。

## 3. 文档修正

- [x] 3.1 英文 README：Node 22.12+、文件监视增量刷新、轮询 1.2s、内存限制描述。
- [x] 3.2 中文 README：同步 Node 要求、监视与内存描述。
- [x] 3.3 AGENTS：修正 Node 版本、内存限制与文件监视相关描述。

## 4. 恢复失败提示

- [x] 4.1 `useWorkspaceConfig` 在 `markRestoreFailure` 中调用 `showToast`（错误级，含文件名与路径变更说明）。
- [x] 4.2 保持历史条目降级与其余文件恢复逻辑不变。
- [x] 4.3 运行恢复测试转绿。

## 5. E2E 暴露的目录竞态修复

- [x] 5.1 新增 `RemotePathPicker.test.tsx`：用可控 Promise 复现旧目录请求晚返回覆盖新目录（红）。
- [x] 5.2 `RemotePathPicker` 增加请求序号，只允许最新目录请求写回 items/currentPath/error/loading。
- [x] 5.3 单测转绿。
- [x] 5.4 移除 e2e 对 gitignored `tests/logs/large_dummy.log` 的依赖，改为在 `tmp_path` 生成 5000 行日志。
- [x] 5.5 等待日志视图 aria 状态报告目标行数，避免读到上一帧或隐藏面板（CI flake）。

## 6. 验证

- [x] 6.1 `python3 -m pytest tests/unit/test_ci_runtime_matrix.py tests/unit/test_documentation_accuracy.py -q`
- [x] 6.2 `python3 -m pytest -q` 全绿。
- [x] 6.3 `npm test`、`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build` 全绿。
- [x] 6.4 `ruff check backend tests` 通过。
- [x] 6.5 `npm run e2e` light 套件通过（本地 Node 22）。
- [x] 6.6 `openspec-cn validate post-014-hardening --strict` 通过。
- [x] 6.7 推送后观察 CI/E2E workflow 全绿（GitHub Actions 环境）。

## 7. 收尾

- [x] 7.1 更新 task checkbox 并归档变更。
- [x] 7.2 提交代码（按仓库提交风格）。
