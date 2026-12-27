# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `host::tests::export_logs_rejects_overwriting_any_opened_source_file`；旧代码导出到其他打开会话源文件成功并覆盖 `b.log`（期望 `InvalidInput`）。

## 2. 实现

- [x] 2.1 `state.rs` 新增 `AppState::any_open_source_matches` 共享防线（锁外逐会话比较原路径与 gzip 派生源）。
- [x] 2.2 `export_logs` 写入前检查全部已打开会话 + 当前导出快照路径。

## 3. 验证

- [x] 3.1 目标宿主测试（单会话既有 + 多会话新增）通过。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
