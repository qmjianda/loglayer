# Proposal

## Why

0.1.4 已发布，但发布后的工程基线仍有几处缺口：CI 没有 e2e（58 个用例只在本地跑）、Node 20 已 EOL 且 Actions 仍在 Node 20 运行时、公开文档仍描述“监视不会自动重建索引”等过期行为，工作区恢复失败也只有控制台日志。先用低风险收尾补齐可信度，再进入需要方案设计的编码支持（P2）。

## What Changes

- CI 运行时矩阵从 Node 20/22 调整为 Node 22/24；`package` 与 `release` job 使用 Node 22；`package.json` engines 收紧为 `>=22.12.0`。
- 升级 GitHub Actions 到 Node 24 运行时版本（checkout、setup-node、setup-python、upload/download-artifact、Docker actions、gh-release）。
- 新增独立 E2E workflow：PR、手动触发与每日定时运行 light e2e（`npm run e2e`），安装 Playwright chromium，失败保留日志。
- 同步英文/中文 README 与 AGENTS：文件监视已支持追加增量刷新、Node 版本要求、内存限制描述、轮询间隔。
- 工作区恢复遇到文件不存在/打开失败时，在结束 loading 并降级为历史文件的同时弹出错误 toast。
- 修复 RemotePathPicker 的目录请求竞态：较早的目录加载晚返回时不得覆盖最新目录（由 E2E CI 暴露）。
- 运行 `npm audit fix` 修复 dev-only 依赖告警（cross-spawn、browserslist、undici）。

## Capabilities

### New Capabilities

（无）

### Modified Capabilities

- `ci-pipeline`: 运行时矩阵改为 Node 22/24，发布 job 使用 Node 22；新增 light e2e 回归 job 与触发策略。
- `documentation-accuracy`: 公开文档的运行时要求、文件监视行为与内存/限制描述必须与实现一致。
- `workspace-persistence`: 恢复文件不存在时除了降级为历史文件，还要给出可见错误提示。
- `remote-dialog-fallback`: 远程路径选择器的目录加载只应用最新请求，旧请求晚返回不得覆盖当前目录。

## Impact

- `.github/workflows/ci.yml`、`.github/workflows/release.yml`、新增 `.github/workflows/e2e.yml`
- `package.json`、`package-lock.json`
- `README.md`、`AGENTS.md`
- `frontend/src/hooks/useWorkspaceConfig.ts` 与恢复测试
- `frontend/src/components/RemotePathPicker.tsx` 与新增竞态测试
- 不改变后端 API、数据格式或发布产物内容；现有用户行为增加恢复失败提示，并修复快速切换目录时内容被旧响应覆盖的问题。
