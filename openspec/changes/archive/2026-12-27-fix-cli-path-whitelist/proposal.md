# Proposal

## Why

允许根目录白名单（`local-access-security`）要求所有接收文件系统路径的入口都校验真实路径并拒绝/跳过越界路径，包括 CLI 位置参数。但当前实现存在绕过：

1. `host.rs::Ready` 直接遍历 `pending_cli_paths`，对文件调用 `Session::open`、对目录直接设置 `workspace_dir`，**完全没有 `state.path_allowed` 校验**。任何 RPC 客户端都可以先调用 `CliOpenPaths { paths: ["/etc/passwd" 或白名单外目录] }`，再调用 `Ready` 绕过白名单打开任意文件/切换工作区（只读模式下也可用），构成访问控制绕过。
2. `main.rs` 启动时对 CLI 位置参数做日志合法性校验，但同样未按 `AccessPolicy` 过滤越界路径；越界文件会被保留在 `pending_cli_paths` 等待 `Ready` 打开，且不打印跳过错误（规范要求「CLI 位置参数超出白名单时 MUST 跳过打开并打印错误」）。

先红：新增 `host::tests::cli_paths_outside_allowed_roots_are_skipped_by_ready`，初始失败：白名单外文件 `secret.log` 与目录均返回 `ok: true` 且被打开/切换工作区。

## What Changes

- `host.rs::Ready`：对每个 pending 路径先检查 `state.path_allowed(&raw_path)`；越界则打印 `[CLI] Path outside allowed roots: ...` 并追加 `ReadyItem { path, file_id: "", ok: false }`，不打开文件、不切换工作区。
- `main.rs`：在启动校验前解析 `AccessPolicy`，用 `policy.path_allowed(&raw)` 过滤 CLI 位置参数；越界路径打印错误并跳过（不保留在 `pending_cli_paths`），其余文件继续原有非法日志预检。`state` 复用同一 `policy` 克隆。
- 新增宿主回归测试覆盖白名单内文件正常打开、越界文件/目录被跳过且工作区不被切换。

## Capabilities

### Modified Capabilities

- `local-access-security`：`CliOpenPaths`/`Ready` 与 CLI 位置参数必须执行允许根目录白名单校验，越界路径跳过且打印错误。

## Impact

- 本地宿主：`crates/loglayer-local/src/host.rs`、`crates/loglayer-local/src/main.rs`
- 协议/前端无变化、不改版本号。
