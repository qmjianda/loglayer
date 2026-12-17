# Tasks

## 1. 验收测试（先红）

- [x] 1.1 后端单测：`_normalize_cli_paths` 相对路径归一化、去重、缺失路径跳过并提示。
- [x] 1.2 后端单测/集成：`POST /api/cli/open_paths` 在无连接时排队，`POST /api/ready` 消费并打开多个文件/设置文件夹工作区；队列清空后再次 ready 不重复打开。
- [x] 1.3 后端单测/集成：有活动连接时 `POST /api/cli/open_paths` 立即应用；支持多个文件与目录；超出 allowed-root 返回失败但不影响其他路径。
- [x] 1.4 后端单测：已有实例转发函数发送 JSON paths 与可选 Bearer token，并处理 401/连接失败提示。
- [x] 1.5 前端测试/契约：`WebBridge.ready()` 等待 WebSocket open 后调用 `/api/ready`（或等价可测逻辑）。
- [x] 1.6 运行新增测试确认失败（红）。

## 2. 实现

- [x] 2.1 `cli.py` 新增路径归一化、`_apply_cli_paths`、待处理队列与 `/api/cli/open_paths`；`/api/ready` 消费待处理路径。
- [x] 2.2 `main()` 支持全部 paths：新实例预入队；已有实例转发路径+token 并打开正确 URL；移除旧 `on_ready` 晚注册逻辑。
- [x] 2.3 `frontend/src/bridge_client.ts` 的 `ready()` 等待 WS 连接（超时兜底）。
- [x] 2.4 更新 README CLI 说明（多文件/文件夹、已有实例行为）。

## 3. 验证

- [x] 3.1 目标 pytest、全量 pytest、ruff 通过。
- [x] 3.2 前端 tsc、lint、format:check、目标 vitest、全量 vitest、build 通过。
- [x] 3.3 手工/集成验证 CLI：新实例文件、多文件、文件夹、已有实例转发、缺失路径。
- [x] 3.4 `openspec-cn validate fix-cli-path-open --strict` 通过并归档。
