# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `crates/loglayer-local/tests/cli_port_zero.rs`；初始日志为 `http://127.0.0.1:0`。

## 2. 实现

- [x] 2.1 `main.rs` 绑定后读取 `listener.local_addr().port()` 并用于 `base_url`/访问 URL/浏览器地址。

## 3. 验证

- [x] 3.1 CLI 集成测试转绿。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
