# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `host::tests::watch_refresh_publishes_updating_state_then_ready`；初始失败：事件序列仅 `[Ready]`（期望 `[Updating, Ready]`）。

## 2. 实现

- [x] 2.1 `spawn_watch_job` 在登记 watch_job_seq 时置 `Updating`（非 updating 时递增 revision/sequence）并广播 `FileWatchUpdated`。
- [x] 2.2 失败/取消分支通过 `restore_watch_ready_after_failure` 栅栏恢复 `Ready` 并广播。

## 3. 验证

- [x] 3.1 新测试转绿。
- [ ] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
