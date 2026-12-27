# Proposal

## Why

CLI `--port` 使用 `u16` 解析并允许 `0`（让操作系统分配临时端口），`TcpListener::bind("host:0")` 也能成功绑定；但 `main.rs` 随后仍用原始 `port=0` 拼接日志 URL、带令牌访问 URL 与浏览器打开地址，输出 `http://127.0.0.1:0`，用户无法访问也无法从日志获知实际端口。

先红：新增 `crates/loglayer-local/tests/cli_port_zero.rs` 启动 `loglayer --no-browser --port 0`，监听日志为 `http://127.0.0.1:0`（期望非 0 实际端口）。

## What Changes

- 绑定成功后通过 `listener.local_addr()` 读取实际端口（回退原始 `port`），用于 `base_url`、启动日志、`url_with_token` 访问 URL 与浏览器自动打开地址。
- 新增 CLI 集成测试验证 `--port 0` 日志输出实际非零端口并清理子进程。
- 不改变非 0 端口行为、token 策略或 host 处理。

## Capabilities

### Modified Capabilities

- `local-access-security`：CLI 监听临时端口时输出的监听/访问 URL 使用实际绑定端口。

## Impact

- 本地宿主：`crates/loglayer-local/src/main.rs`、新增 `crates/loglayer-local/tests/cli_port_zero.rs`
- 协议/前端无变化、不改版本号。
