# Proposal

## Why

CLI `--host ::1` 时 `main.rs` 直接拼接 `format!("{host}:{port}")` 与 `http://{host}:{actual_port}`，日志/浏览器地址输出 `http://::1:44388` 这类非法 URL（IPv6 字面量必须写成 `http://[::1]:port`），浏览器自动打开失败且用户复制 URL 无法访问；`--host ::` 同样生成非法访问地址。

先红：新增 CLI 集成测试 `crates/loglayer-local/tests/cli_ipv6_host_url.rs` 启动 `--host ::1 --port 0 --no-browser`，初始日志为 `http://::1:44388`（断言应以 `http://[::1]:` 开头失败）。

## What Changes

- `main.rs` 新增 `format_host_for_url`/`format_listen_addr`/`format_url_host`：IPv6 字面量（含冒号、未带方括号）统一用 `[]` 包裹用于 bind 地址与 HTTP URL；已带 `[]` 保持不变；`0.0.0.0` 回环访问地址仍映射 `127.0.0.1`，`::`/`[::]` 未指定 IPv6 映射 `[::1]`。
- 启动日志、带令牌访问 URL、浏览器打开地址统一使用合法基础 URL。
- 新增集成测试与 `main.rs` 单测覆盖 IPv4/主机名/IPv6 输入。

## Capabilities

### Modified Capabilities

- `local-access-security`：IPv6 回环监听地址在启动日志与访问 URL 中使用方括号字面量形式。

## Impact

- 本地宿主：`crates/loglayer-local/src/main.rs`、新增 `crates/loglayer-local/tests/cli_ipv6_host_url.rs`
- 协议/前端无变化、不改版本号。
