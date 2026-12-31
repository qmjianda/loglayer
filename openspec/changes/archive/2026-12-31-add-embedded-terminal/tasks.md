# Tasks

> 状态：2026-12-31 评估后决定暂不启用内嵌终端，实现已回滚（保留 `/rpc` Origin 加固）；本变更保留作为后续评估/恢复的设计记录，以下实现任务未完成。

## 1. 规格与验收测试（红）

- [ ] 1.1 宿主 access 单测：默认关闭终端、`LOGLAYER_ALLOW_TERMINAL`/`--allow-terminal` 解析、只读互斥退出码、令牌校验；`origin_allowed` 覆盖同源/回环/跨源/null/非 http/userinfo/缺 Origin。
- [ ] 1.2 宿主 terminal 集成测试：未启用 403、只读 403、错令牌 401、非法 Origin 403、并发上限 429；启用后 `/terminal/ws` 收到 `ready`，输入 `echo` 输出回显，`resize` 不中断，`exit` 返回退出码；断开后额度释放且可重建；/rpc 跨源 Origin 403。
- [ ] 1.3 前端 Vitest：`TerminalPanel` 占位/连接/输出/退出重建与主题；`openTerminalPanel` 参数；`useCommands` 终端入口开关；`EditorArea` 恢复布局把 terminal 面板改为不自动连接；`getRuntimeInfo` 能力标记。
- [ ] 1.4 新增 Playwright e2e：以 `--allow-terminal` 启动宿主，命令面板打开终端并输入 `echo loglayer-terminal-e2e` 断言输出；未启用宿主不出现终端入口且 `/terminal/ws` 403。运行确认红灯。

## 2. 宿主与协议实现

- [ ] 2.1 `access.rs` 增加 `allow_terminal`、`AccessPolicy::terminal_enabled()`、`origin_allowed` 及单测；`main.rs` 增加 `--allow-terminal` CLI/env、与 `--read-only` 冲突 exit(2)、`/health` 返回 `terminalEnabled`。
- [ ] 2.2 `crates/loglayer-protocol/src/rpc.rs` 的 `Platform` 结果增加 `terminal_enabled`，`host.rs` 填充能力标记，运行 `npm run protocol:generate`。
- [ ] 2.3 `terminal.rs` 实现 `TerminalService`、`/terminal/ws` 路由、Gate 顺序（allow → read_only → token → Origin → semaphore）、PTY 会话（shell/cwd/尺寸、reader/writer 线程、有界 channel 背压、exit 轮询、断开清理、输入大小上限）与集成测试通过。
- [ ] 2.4 `rpc.rs` 复用 `origin_allowed` 拒绝跨源 `/rpc` 握手并补充测试。
- [ ] 2.5 `main.rs` 合并终端路由、构造 `TerminalService`，`Cargo.toml` 增加 `portable-pty` 依赖并完成 `cargo check/test`。

## 3. 前端实现

- [ ] 3.1 安装 `@xterm/xterm`、`@xterm/addon-fit`；新增 `TerminalPanel.tsx`（动态导入 xterm、WS 帧协议、主题、fit/resize、占位/断开/退出重建状态、使用 `authWebSocketUrl` 与统一 base URL helper）。
- [ ] 3.2 `EditorArea.tsx` 注册 `terminal` 组件、恢复布局改写 `connectOnInit:false`、标签页对 terminal 面板显示“终端”；`utils/editorPanels.ts` 新增 `openTerminalPanel`。
- [ ] 3.3 `bridge_client.ts` 新增 `getRuntimeInfo`（保留 `getPlatformInfo` 兼容）、`usePlatformInfo` 暴露 `terminalEnabled`；`useCommands.ts`/`App.tsx` 接入“新建终端”命令与 `dockApiRef`，未启用时禁用入口。

## 4. 验证与收口

- [ ] 4.1 运行 `cargo test --workspace`、`cargo check --workspace`、`npm test`、`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check` 并通过。
- [ ] 4.2 运行 light e2e（或说明环境未执行原因），覆盖新增终端用例；验证初始产物中 xterm 为异步 chunk。
- [ ] 4.3 勾选 tasks、`npx --yes openspec-cn validate --strict` 通过；不修改版本号/不发布。
