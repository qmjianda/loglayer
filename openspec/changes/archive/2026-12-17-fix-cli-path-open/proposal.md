# Proposal

## Why

- 已有 LogLayer 实例运行时执行 `loglayer <file|folder>`：CLI 只打开浏览器并返回，完全忽略传入路径。
- 新启动实例的 CLI 路径由 `frontendReady` 信号触发，但监听器在打开浏览器之后才注册，且前端 `/api/ready` 可能早于 WebSocket 连接建立；信号丢失后文件/文件夹不生效。
- `args.paths` 只处理 `paths[0]`，多个文件/混合参数被静默忽略；路径不存在也无提示。

## What Changes

- 新增统一 CLI 路径应用逻辑，支持多个文件与文件夹（全部处理、相对路径按调用进程 cwd 归一化、缺失路径给出提示、继续遵守 `--allowed-root`）。
- 新增 `POST /api/cli/open_paths`：已有实例收到 CLI 转发路径后，若前端已连接则立即打开；否则暂存，待前端 `/api/ready` 时消费一次。
- 新启动实例的 CLI 路径预先进入待处理队列，前端 `/api/ready` 时应用一次（避免刷新重复打开）。
- 已有实例运行时的 CLI 通过 HTTP 转发路径（携带显式 token），失败时打印明确提示。
- 前端 `WebBridge.ready()` 等待 WebSocket 建立（或超时）后再通知后端就绪，避免初始 `fileLoaded`/`workspaceOpened` 广播丢失。
- 更新 README CLI 说明并补后端/前端回归测试。

## Capabilities

### Modified Capabilities

- `app-shell-controls`（或 CLI 启动路径能力）：补充 CLI 多路径、已有实例转发与就绪竞态约束。

## Impact

- 后端：`backend/loglayer/cli.py`（CLI 参数处理、路径队列/应用、转发、`/api/ready`、新端点）。
- 前端：`frontend/src/bridge_client.ts`（`ready()` 等待 WS 连接）。
- 测试：新增后端单测/集成测试，前端 bridge 测试；README 同步。
