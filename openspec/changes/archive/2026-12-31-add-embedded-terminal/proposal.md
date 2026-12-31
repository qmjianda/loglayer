## Why

日志排查时用户常在 LogLayer 之外反复切到终端执行 `tail -f`、`grep`、`kubectl logs`、`ssh` 等命令，界面割裂且无法带着当前日志目录/过滤上下文继续操作。需要提供浏览器内的交互式终端面板，同时不能把宿主机的命令执行能力默认暴露给任意页面。

## What Changes

- 新增本地宿主可选交互式终端（方案 A）：依赖 `portable-pty` 启动 PTY shell，经独立 WebSocket `/terminal/ws` 与浏览器端 `@xterm/xterm` 双向传输（二进制数据帧 + JSON 控制帧）。
- 新增 CLI/环境开关 `--allow-terminal` / `LOGLAYER_ALLOW_TERMINAL=1`，默认关闭；未开启返回 403。与 `--read-only` 同时启用时启动失败（exit 2），只读模式始终拒绝终端连接。
- 新增 Origin 校验：`/terminal/ws` 与 `/rpc` 对携带 `Origin` 的浏览器握手校验允许来源（同源或回环源），拒绝跨源网页连接；终端连接继续复用现有令牌策略。
- 新增终端会话管理：单连接独立会话、默认 shell、cwd、行列 resize、UTF-8 原始字节流、有界队列背压、并发会话上限、连接断开即终止进程与清理资源，不经过 `WorkspaceHost` 单写者队列，不写入工作区状态。
- 新增前端终端面板：dockview 注册 `terminal` 组件，xterm.js/addon-fit 动态加载，跟随明暗主题；命令面板新增“新建终端”；从布局恢复的终端只显示占位与“新建终端”按钮，不自动拉起进程；宿主未开启终端时入口不可用。
- `/health` 与 RPC `get_platform` 结果暴露 `terminalEnabled` 能力标记（不含令牌/路径）。
- **BREAKING**：`RpcResult::Platform` 新增 `terminal_enabled` 字段（协议生成类型同步）。

## Capabilities

### New Capabilities

- `embedded-terminal`: 本地宿主 PTY 终端会话、`/terminal/ws` 帧协议与流控、会话生命周期与并发上限、前端终端面板与命令入口、布局恢复占位、能力探测与默认关闭的安全门禁。

### Modified Capabilities

- `local-access-security`: 新增 `--allow-terminal` 显式授权开关及与只读模式的冲突规则；新增 WebSocket 握手的 Origin 白名单限制（覆盖 `/terminal/ws` 与 `/rpc`）。

## Impact

- 宿主：`crates/loglayer-local/src/terminal.rs`（新增）、`main.rs`（CLI/路由/能力标记）、`access.rs`（allow_terminal、Origin 校验）、`rpc.rs`（Origin 校验、平台结果字段）、`Cargo.toml`（`portable-pty` 依赖）。
- 协议：`crates/loglayer-protocol/src/rpc.rs` 的 `RpcResult::Platform` 增加 `terminal_enabled`，重新生成 `frontend/src/generated/`。
- 前端：`frontend/src/components/TerminalPanel.tsx`（新增）、`EditorArea.tsx`（注册组件/恢复占位）、`utils/editorPanels.ts`（打开终端面板）、`useCommands.ts`/App 命令入口、`bridge_client.ts`/`usePlatformInfo.ts`（能力标记）、`utils/auth.ts` 复用令牌注入；新增依赖 `@xterm/xterm`、`@xterm/addon-fit`。
- 测试：宿主单测（门禁/Origin/PTY 输出/上限/清理）、前端 Vitest（面板/恢复占位/命令入口/能力判断）、Playwright e2e（开启后可输入输出；关闭/只读拒绝）。
- 不修改版本号、不发布。
