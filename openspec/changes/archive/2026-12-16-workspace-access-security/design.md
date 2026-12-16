# Design

## Context

参见 `proposal.md - Why`。后端是单进程 FastAPI 应用（`backend/loglayer/cli.py`），默认只监听 `127.0.0.1`，前端为同源静态资源（开发模式跨端口 `localhost:3000` → `127.0.0.1:12345`）。前端存在 `bridge_client.ts` 的统一 `requestJson` 与组件/hooks 内的直接 `fetch` 调用（`DebugOverlay`、`useFileWatch`、`useFileState`、`usePluginWidgets`、`useRemotePathPicker`、`utils/index.ts`），WebSocket 在 `bridge_client.ts` 中建立。

## Goals / Non-Goals

**Goals:**
- 用最小侵入的访问策略（令牌 / 只读 / 根目录白名单）保护本地服务，默认回环无令牌行为完全兼容。
- 中间件 + 端点路径校验集中处理，避免每个路由重复鉴权逻辑。
- 前端凭据单点管理且不泄漏到地址栏、localStorage 或 console。

**Non-Goals:**
- 不引入用户账户、多角色权限、会话登录或 HTTPS 终止。
- 不改变内部索引/搜索缓存 SQLite（`.loglayer/cache.db`、`workspace.db` 读取时打开）的自动维护策略；只读模式只拦截显式写入 API（导出文件、工作区状态/文件历史、书签持久化、旧配置保存、缓存配置/清理）。
- 不保护 `/docs`、`/openapi.json` 与静态资源；`/api/version` 保持公开。
- 不改造原生文件对话框（仍由远程路径选择器承担）。

## Decisions

1. **新建 `backend/loglayer/access.py` 承载不可变 `AccessPolicy`**
   - 字段：`token: str | None`、`read_only: bool`、`allowed_roots: tuple[str, ...]`、`generated_token: bool`。
   - 提供 `from_env()`（解析 `LOGLAYER_TOKEN`、`LOGLAYER_READ_ONLY`、`LOGLAYER_ALLOWED_ROOTS`）、`resolve(...)`（合并 CLI 参数并在非回环且无令牌时用 `secrets.token_urlsafe(24)` 生成）、`token_matches(candidate)`（`secrets.compare_digest`）、`path_allowed(path)` / `require_path(path)`（`realpath` + `normcase` + `commonpath`，拒绝跨盘/前缀伪造与符号链接逃逸）。
   - 备选：在每个路由内手写鉴权——重复且易漏；使用第三方 auth 库——超出本地单用户场景且违背"不过度设计"。

2. **策略挂在 `app.state.access_policy`，由 ASGI 中间件统一执行**
   - `main()` 在启动 uvicorn 线程前设置策略；模块导入默认 `AccessPolicy.from_env()`，测试可直接替换 `app.state.access_policy`。
   - HTTP 中间件：仅处理 `/api/*` 且排除 `/api/version`；令牌校验失败返回 401（带 `WWW-Authenticate: Bearer`）；只读模式按显式 `(method, path)` 集合返回 403。中间件注册在 CORS 之前（Starlette 中后注册的 CORS 位于外层），保证错误响应仍带 CORS 头。
   - 白名单校验放在端点入口调用 `_require_allowed_path(path)`，因为只有各端点知道哪个字段是文件系统路径；空 `folder_path` 表示当前（已受控）工作区，跳过检查。
   - WebSocket 端点在 `manager.connect` 之前校验 `token` 查询参数，失败直接 `close(code=1008)`，不注册连接。

3. **CLI 参数与自动令牌**
   - 新增 `--token`、`--read-only`、`--allowed-root`（`action="append"`）。参数优先于环境变量；`--read-only` 与环境变量取或；白名单合并去重。
   - 回环判断用 `ipaddress` + `localhost`，兼容 IPv6 方括号；非回环且未配置令牌自动生成并在启动输出/浏览器 URL 追加 `?token=...`。
   - CLI 位置参数在调用 `set_workspace_dir` / `open_file` 前用同一策略校验，越界时打印错误并跳过。

4. **前端 `frontend/src/utils/auth.ts` 单点凭据**
   - `getAuthToken()` 惰性初始化：优先 URL `?token=`，写入 module 变量 + `sessionStorage['loglayer.authToken']`，然后用 `history.replaceState` 移除查询参数；否则从 sessionStorage 读取。存储不可用（隐私模式）时回退内存变量。
   - 导出 `apiFetch(input, init)`（通过 `Headers` 合并 Authorization，不覆盖 Content-Type）、`authWebSocketUrl(url)`、`resetAuthTokenCache()`（测试用）。
   - `bridge_client.ts` 的 `requestJson`、工作区搜索、导出及全部直接 `fetch` 的 hooks/组件改走 `apiFetch`；WebSocket 建连使用 `authWebSocketUrl`。
   - 无效/缺失令牌时沿用既有失败处理（`requestJson` 抛 `BridgeHttpError`，调用方返回 false/空结果）。

5. **测试策略（ATDD 先红后绿）**
   - 单元测试 `tests/unit/test_access_policy.py`：白名单真实路径/符号链接/跨盘/未配置、环境变量解析、非回环自动令牌与显式令牌优先、`main` 解析参数与 URL 拼接可测试辅助函数。
   - 集成测试 `tests/integration/test_access_security.py`：TestClient 验证 401/200/403、`/api/version` 公开、WS 1008/正常连接、只读拒绝且不产生副作用、白名单内成功/外 403、无白名单兼容。
   - 前端 `auth.test.ts` 与 `bridge_client.auth.test.ts`：URL 提取与清理、sessionStorage 恢复、无令牌不附带头、请求头与 WS URL 注入。

## Risks / Trade-offs

- [中间件顺序错误导致 401 响应缺 CORS 头] → 先注册访问中间件再注册 CORS，并用跨域请求头断言或 TestClient 集成测试验证。
- [路径白名单被符号链接或相对路径绕过] → 统一 `realpath` 后 `commonpath` + `normcase`，专门测试符号链接逃逸。
- [只读模式误拦截计算类 POST] → 使用显式写入端点集合而非"所有 POST"，测试 `sync_all` 不被 403。
- [前端遗漏直接 fetch 调用导致带令牌服务下部分功能失效] → 全局 grep 所有 `fetch(` 调用点并逐一迁移，新增静态断言/审查任务。
- [令牌出现在 URL 历史或日志] → 启动后立即从地址栏移除，sessionStorage 按标签页隔离，不写入 localStorage/console；启动输出仅打印一次访问 URL。

## Migration Plan

1. 先写后端/前端验收测试并运行确认失败（红）。
2. 新增 `access.py` 与前端 `auth.ts`，接入 CLI 中间件、端点路径检查与前端请求封装。
3. 更新 README/DEPLOY 文档并运行全部相关测试、`pytest`、`npm test`、`tsc`、`lint`、`format:check`、`build`、`ruff`。
4. 回滚：新参数与环境变量均为可选，移除新模块/中间件与前端封装即可恢复；无数据迁移。
