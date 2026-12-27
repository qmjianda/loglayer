# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `crates/loglayer-local/tests/cli_ipv6_host_url.rs`；初始监听日志 `http://::1:44388`。

## 2. 实现

- [x] 2.1 `main.rs` 新增 IPv6 方括号格式化 helper 并用于 bind 地址、启动 URL、令牌 URL 与浏览器地址。

## 3. 验证

- [x] 3.1 新集成测试与 `main.rs` 单测覆盖 IPv4/主机名/IPv6/未指定地址。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
