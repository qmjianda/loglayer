# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `host::tests::cancel_during_encoding_switch_does_not_commit`；初始失败：取消后返回 `Ok((_, Ack { ok: true }))` 且编码提交为 GBK。

## 2. 实现

- [x] 2.1 `SetFileEncoding` 使用传入 RPC 取消令牌作为 `active_cancel`（替换并取消旧任务）。
- [x] 2.2 `CommitEncoding` 携带取消令牌，actor 提交前检查取消并返回 `Cancelled`。

## 3. 验证

- [x] 3.1 新测试转绿。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
