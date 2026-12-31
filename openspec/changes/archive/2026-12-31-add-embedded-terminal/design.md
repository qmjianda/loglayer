# Design: 内嵌交互式终端

## Context

LogLayer 是本地 Rust/Axum 宿主 + 浏览器 React 前端（dockview 布局、类型化 RPC）。终端需要把宿主机 PTY 能力暴露到浏览器，属于高权限功能；要求默认关闭、独立通道、可背压、不污染日志引擎的 `WorkspaceHost` 单写者与工作区状态。

## Goals / Non-Goals

- Goals：真实交互式 PTY shell、低延迟双向流、有界内存/背压、明确的安全门禁（显式开关、只读互斥、令牌、Origin）、前端按需加载与布局恢复安全占位、可自动验证。
- Non-Goals：shell 沙箱/OS 级隔离、进程持久保活/跨刷新重连（v1 断开即销毁）、Shell Integration（OSC 633）、团队/远程模式使用终端、终端搜索/分屏等高级 addon。

## Decisions

### 1. 依赖：`portable-pty` + `@xterm/xterm` + `@xterm/addon-fit`

- `portable-pty 0.9`（wezterm 维护）封装 Unix PTY 与 Windows ConPTY，避免自研平台代码。
- xterm.js 是 VS Code 及业界事实标准（MIT），精确实现在浏览器中的 ANSI/交互渲染；`addon-fit` 负责容器尺寸自适应。两者 MUST 动态导入，避免增加日志首屏 bundle。
- 不采用自研终端渲染或试图复用现有 LogViewer 虚拟滚动（终端是交互式字符单元模型，不是只读日志行）。

### 2. 进程/线程模型

- 独立 `crates/loglayer-local/src/terminal.rs`，不经过 `WorkspaceHost`，不影响 revision/工作区事件。
- 每个终端会话：
  - 共享 `TerminalService`（在 `main` 构造）：保存 `AccessPolicy`、`Arc<Semaphore>`（默认 4 并发）、会话计数。
  - WS handler 先做 Gate（allow_terminal/read_only/token/Origin/semaphore），再 `openpty` + spawn shell。
  - PTY 读取：标准阻塞 IO，放入独立 `std::thread`，以 8KiB 块读入并通过有界 `tokio::mpsc::channel(32)` 交给 WS 发送；队列满时读取线程阻塞 → PTY 内核缓冲满 → shell 写阻塞，形成端到端背压，内存有界（约 256KiB/会话 + xterm 缓冲）。
  - 输入：独立 writer 线程 + 有界 channel（64 条）调用 `pty.write_all`；WS handler 循环用 `select!` 同时处理 socket 输入、PTY 输出、退出轮询、关闭。
  - 退出：每 100ms `child.try_wait()` 检测（portable-pty 无异步等待），发送 `{"type":"exit","code":...}` 后关闭。
  - 清理：连接关闭/Panic 时 drop writer channel、关闭 master（触发 SIGHUP）、`child.kill()` 并等待短暂回收；semaphore permit 随 guard drop 释放。v1 不做后台保活，刷新/断线即销毁。

### 3. WebSocket 帧协议（`/terminal/ws`）

- 握手 query：`token`（按策略）、`cwd`（可选，存在且为目录才使用，否则回退默认目录）、`cols`/`rows`（可选，钳制到 `cols 20..=500`、`rows 5..=200`，非法用 80x24）。
- Server → Client：Binary = PTY 输出原始字节；Text JSON = `{"type":"ready","sessionId":..,"shell":..}`、`{"type":"exit","code":..}`、`{"type":"error","message":..}`。
- Client → Server：Binary = 输入字节（前端 `TextEncoder`）；Text JSON = `{"type":"resize","cols":..,"rows":..}`。
- 单条输入限制 64KiB，超限忽略/关闭连接（protect memory）。
- 不使用 JSON/base64 包裹数据，避免高频输出膨胀与二次编码。

### 4. 安全门禁（`access.rs` / `rpc.rs` / `terminal.rs`）

- `AccessPolicy` 新增 `allow_terminal: bool`（默认 false）。`LOGLAYER_ALLOW_TERMINAL` 真值或 CLI `--allow-terminal` 开启。`main` 在绑定前校验 `policy.allow_terminal && policy.read_only` → 打印错误并 `exit(2)`。
- `main` 的 CLI 解析新增 `--allow-terminal`（无值 flag，支持 `--flag=value` 时拒绝，与现有 `--read-only` 一致）。
- 终端 WS 顺序：非 allow_terminal → 403；read_only → 403；token 不匹配 → 401；Origin 非法 → 403；semaphore 无额度 → 429；之后升级。
- `Origin` 校验函数放在 `access.rs`，供 `/rpc` 与 `/terminal/ws` 共用：请求带 Origin 时要求 scheme 为 http/https、无 userinfo、主机为回环（`localhost`/`127.0.0.1`/`::1`）或与 `Host` 头主机一致；`Origin: null` 或非法 → 拒绝；缺 Origin 保持非浏览器兼容。用 axum 提取 `HeaderMap`。
- 能力标记：`/health` 与 `RpcResult::Platform` 增加 `terminalEnabled`（`policy.allow_terminal && !policy.read_only`），不含令牌/路径。协议重新生成到 `frontend/src/generated/`。

### 5. 前端集成

- 依赖 `@xterm/xterm`（6.0）与 `@xterm/addon-fit`（0.11）。
- `TerminalPanel.tsx`（懒加载包装 + 实际实现）注册为 dockview `component: 'terminal'`。连接 URL 由 `authWebSocketUrl` 复用现有 token 注入，base 复用 `bridge_client` 的 dev/prod host 解析（抽一个 helper 避免两处漂移）。
- 主题：读取现有 `resolvedTheme`（App / CSS 变量），映射 xterm theme；面板尺寸变化用 `FitAddon.fit()` + 发送 resize（去抖）。
- 状态机：`placeholder`（恢复布局）→ `connecting` → `connected` → `exited/disconnected`（显示“已断开/已退出（code）+ 新建终端”按钮，点击创建新 `terminalId` 会话并连接）。新建的 panel 携带 `connectOnInit: true`；`EditorArea` 在恢复布局 JSON 前把 `terminal` 面板参数改写为 `connectOnInit: false`，确保恢复不自动 spawn。
- 入口：`useCommands` 增加“新建终端”命令（依赖 `onOpenTerminal`、`terminalEnabled`）；`App` 用 `usePlatformInfo` 扩展后的 `terminalEnabled` 控制，`openTerminalPanel(dockApi, cwd)` 在 `utils/editorPanels.ts` 新增（副本面板标题“终端”，params `{ terminalId, cwd, connectOnInit: true }`）。
- 标签页：`LogViewerTab` 对 `terminalId` 面板显示终端图标与“终端”标题。
- 不持久化终端内容/令牌；布局只保存 panel id/title/params（`terminalId`、`connectOnInit:false`、可选 cwd）。

## Risks / Trade-offs

- 阻塞 IO 线程每会话 2 个（reader/writer，writer 空闲等待）；会话上限 4 控制线程数。若后续支持更多会话可改 tokio 线程池/异步 pty。
- portable-pty 的 `kill` 在子进程树清理上依平台而异：通过关闭 master + kill shell 触发 SIGHUP；v1 接受该保证，Windows 由 ConPTY 处理。
- 布局中写死 `terminalId`/cwd 只作展示标识，实际会话不恢复。
- 兼容既有 `getPlatformInfo(): Promise<string>` 调用方：新增独立 `getRuntimeInfo()`（或扩展 hook 返回字段），避免破坏 `RemotePathPicker` 等现有用法。
- Windows CI 需验证 `portable-pty` 编译与 ConPTY 基本会话；交互输出测试在 Unix 覆盖，Windows 至少覆盖门禁与编译。

## Migration Plan

- 新增 CLI flag/环境变量默认关闭，无现有行为变化；协议 `Platform` 结果新增字段需 `npm run protocol:generate` 并提交生成文件。
- 发布说明中提示 `--read-only` 与 `--allow-terminal` 互斥。

## Open Questions

- 无（按评估推荐默认值实施：默认关闭、断开即销毁、Origin 校验一并覆盖 `/rpc`、Windows 纳入构建验证）。
