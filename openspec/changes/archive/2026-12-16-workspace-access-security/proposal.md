# Proposal

## Why

LogLayer 目前没有任何访问控制：当用户使用 `--host 0.0.0.0` 在局域网/Docker 暴露服务时，任何能访问端口的人都可以读取、打开和导出本机任意路径的文件，也能修改工作区状态与书签。README 只能以"仅信任网络使用"警告，缺少可落地的令牌、路径白名单与只读保护。

## What Changes

- 新增访问策略模块：可选 Bearer 令牌（CLI `--token` / 环境变量 `LOGLAYER_TOKEN`）、只读模式（`--read-only` / `LOGLAYER_READ_ONLY=1`）、允许根目录白名单（可重复 `--allowed-root` / `LOGLAYER_ALLOWED_ROOTS`）。
- 令牌启用时保护所有 `/api/*` 端点（`/api/version` 保持公开用于端口探测）与 `/ws` 握手；缺失或错误令牌返回 401（WebSocket 以 1008 关闭）。HTTP 使用 `Authorization: Bearer <token>`，WebSocket 使用 `?token=`。
- 监听非回环地址且未配置令牌时自动生成随机令牌，并在启动 URL/日志中给出带 `?token=` 的访问地址；回环地址未配置令牌时保持零配置兼容。
- 只读模式拒绝导出到文件、工作区状态/文件历史写入、书签持久化写入、缓存配置与清理等显式写入 API（403），读取与计算类接口不受影响。
- 白名单启用时，所有接收文件系统路径的端点（打开文件、列目录、工作区搜索、导出路径、工作区配置/状态路径等）校验路径真实路径位于允许根内，越界返回 403；CLI 位置参数同样受约束。
- 前端统一凭据处理：从 URL 查询参数读取 `token` 后存入 sessionStorage 并立即从地址栏移除；所有 REST 请求（含组件内直接 fetch）附带 Authorization，WebSocket 连接附带 `token` 查询参数。
- 更新 README（中英）与部署文档说明新参数与安全模型；新增后端单元/集成测试与前端鉴权工具测试。

## Capabilities

### New Capabilities

- `local-access-security`: 本地服务的访问控制契约，包括令牌认证、非回环自动令牌、根目录白名单、只读模式与前端凭据注入。

### Modified Capabilities

（无）

## Impact

- 后端：新增 `backend/loglayer/access.py`；`backend/loglayer/cli.py` 增加中间件、WebSocket 校验、路径/只读检查、CLI 参数与启动逻辑。
- 前端：新增 `frontend/src/utils/auth.ts`；`bridge_client.ts` 与直接调用 `fetch` 的 hooks/组件改用统一鉴权请求。
- 文档：`README.md`、`DEPLOY.md`。
- 测试：新增 `tests/unit/test_access_policy.py`、`tests/integration/test_access_security.py`、`frontend/src/utils/auth.test.ts`、`frontend/src/bridge_client.auth.test.ts`。
- 默认行为兼容：`127.0.0.1` 且未设置令牌/只读/白名单时，现有启动方式与 e2e 流程不变。
