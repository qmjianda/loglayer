# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `tests/unit/test_access_policy.py`：验证白名单 realpath/符号链接/未配置兼容、环境变量解析、非回环自动生成令牌、显式令牌优先、URL 拼接与 CLI 参数解析。
- [x] 1.2 新增 `tests/integration/test_access_security.py`：验证令牌 401/200、`/api/version` 公开、WS 1008 与正常连接、只读模式 403 与计算端点放行、白名单越界 403 与范围内成功、默认无限制兼容。
- [x] 1.3 新增 `frontend/src/utils/auth.test.ts` 与 `frontend/src/bridge_client.auth.test.ts`：验证 URL 提取/清理/sessionStorage 恢复、无令牌不附带头、fetch 头与 WebSocket URL 注入。
- [x] 1.4 运行上述测试确认失败（红）。

## 2. 后端访问策略与集成

- [x] 2.1 新增 `backend/loglayer/access.py` 实现 `AccessPolicy`、环境解析、令牌生成/比较、路径白名单校验。
- [x] 2.2 在 `backend/loglayer/cli.py` 接入中间件（令牌 401、只读 403、`/api/version` 公开）、WebSocket `?token=` 校验（1008）、端点路径白名单检查与 403。
- [x] 2.3 在 `cli.py` 增加 `--token`、`--read-only`、`--allowed-root` 参数解析、环境变量合并、非回环自动令牌与带 token 的访问 URL 输出，CLI 位置参数受白名单约束。
- [x] 2.4 运行后端单元与集成测试确认变绿。

## 3. 前端凭据注入

- [x] 3.1 新增 `frontend/src/utils/auth.ts`：URL token 提取/清理/sessionStorage 缓存、`apiFetch`、`authWebSocketUrl`、测试重置函数。
- [x] 3.2 迁移 `bridge_client.ts`（requestJson、workspace search、export、WebSocket URL）与所有直接 `fetch` 调用点（DebugOverlay、useFileWatch、useFileState、usePluginWidgets、useRemotePathPicker、utils/index.ts）到统一鉴权请求。
- [x] 3.3 运行前端鉴权测试与相关组件测试确认变绿。

## 4. 文档与全量验证

- [x] 4.1 更新 `README.md`（中英）与 `DEPLOY.md` 说明令牌、只读模式、允许根目录及非回环自动令牌行为。
- [x] 4.2 运行 `python3 -m pytest tests/unit tests/integration`、`ruff check backend tests`、`npx vitest run`、`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build` 全部通过。
- [x] 4.3 运行 `openspec-cn validate workspace-access-security --strict`，归档并同步主规范（用户确认提交前）。

## Workflow follow-up

- 在用户确认后归档该变更并提交。
