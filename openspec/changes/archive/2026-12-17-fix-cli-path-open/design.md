# Design

## Context

CLI 入口在 `cli.py:main()`：探测端口后若已有 LogLayer 实例则直接打开浏览器并 return，不处理 `args.paths`。新实例由前端 `POST /api/ready` 触发 `bridge.frontendReady`，但 `main()` 在 `webbrowser.open()` 之后才注册 `on_ready`，且前端 `ready()` 在 WebSocket `open` 前发出；此外 `on_ready` 仅取 `args.paths[0]`。后端 `frontendReady`/`workspaceOpened` 通过 WebSocket 广播，连接未建立时事件丢失。

## Decisions

### 1. 共享 `_apply_cli_paths(paths)`，支持多路径

- 路径在 CLI 进程内 `expanduser + abspath` 后去重；不存在的路径打印 `[CLI] Path not found: ...` 并跳过。
- `_apply_cli_paths` 按 `AccessPolicy.path_allowed` 校验，目录调用 `bridge.set_workspace_dir` + `workspaceOpened.emit`，文件调用 `bridge.open_file(cli_file_id(abs), abs)`；返回每项 `{path, kind, ok, error?}` 结果。
- 单次多文件全部 open；多目录按顺序切换工作区（最后一个生效）。

### 2. 已有实例通过 HTTP 转发

- 新增 `CliOpenPathsRequest(paths: list[str])` 与 `POST /api/cli/open_paths`（受现有访问控制中间件保护）。
- 若 `manager.active_connections` 非空，立即 `_apply_cli_paths` 并返回结果；否则加入待处理队列，返回 `dispatched=false`。
- CLI 已有实例分支使用 `urllib.request` 向 `http://127.0.0.1:{port}/api/cli/open_paths` POST；如提供 `--token`（或 `LOGLAYER_TOKEN`）则带 `Authorization: Bearer`；HTTP 401/403/连接失败打印明确错误仍打开浏览器。
- 已有实例探测到后仍按原行为打开浏览器 URL（带显式 token 时拼接 `?token=`）。

### 3. 待处理队列与 `/api/ready` 一次性消费

- 模块级 `_pending_cli_paths` + `threading.Lock`；`main()` 新实例在启动服务前写入已归一化路径。
- `POST /api/ready`：先 `bridge.ready()`，再取出全部待处理路径执行一次并清空（页面刷新不会重复打开）。
- 移除 `main()` 中依赖 `frontendReady` 注册时机的旧 `on_ready` 逻辑，保留 `bridge.ready()` 信号供其他监听方使用。

### 4. 前端 ready 等待 WebSocket 建立

- `WebBridge` 构造时创建 `wsOpenPromise`，`onopen` resolve；`ready()` 等待该 Promise（5 秒超时兜底）后再 POST `/api/ready`，保证后端随后广播的 `fileLoaded`/`workspaceOpened` 不会先于 WS 连接丢失。

## Non-Goals

- 不改变文件夹作为工作区（仅设置 workspace root + 恢复工作区状态，不递归打开所有日志）的既有语义。
- 不新增 CLI 子命令/选项。
