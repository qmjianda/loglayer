# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `host::tests::export_logs_rejects_overwriting_opened_source_file`；旧代码触发 `SIGBUS` 崩溃。
- [x] 1.2 新增 `host::tests::export_logs_applies_spec_line_limit`；旧代码输出 100001 行（期望 100000）。

## 2. 实现

- [x] 2.1 `access.rs` 新增 `paths_refer_to_same_file` 与别名/符号链接/硬链接单测。
- [x] 2.2 `export_logs` 在截断输出前拒绝同源文件（含 gzip 源/派生源），返回 `InvalidInput`。
- [x] 2.3 `loglayer_core::export` 新增 `MAX_EXPORT_LINES`，两个导出入口共用。

## 3. 验证

- [x] 3.1 目标测试（2 个宿主回归 + 访问控制单测）通过。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
