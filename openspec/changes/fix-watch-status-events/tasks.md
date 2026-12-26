# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `host::tests::watch_status_transitions_emit_events_without_duplicates`：重复 unavailable 收到重复事件先失败；快速路径恢复无事件。

## 2. 实现

- [x] 2.1 读取元数据失败分支仅在状态实际变为 unavailable 时广播 `FileWatchUpdated`。
- [x] 2.2 快速路径 `unavailable -> ready` 恢复时在文件身份/版本栅栏校验后递增 revision/sequence 并广播事件；状态未变不广播。

## 3. 验证

- [x] 3.1 新测试转绿。
- [ ] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
