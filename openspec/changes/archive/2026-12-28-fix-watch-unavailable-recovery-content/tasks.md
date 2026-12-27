# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `host::tests::unavailable_recovery_refreshes_same_size_mtime_rewrite`（移走文件→恢复 `unavailable`→同大小同 mtime 改写→移回）。
- [x] 1.2 旧实现运行目标测试失败：`change` 为 `unchanged`（期望 `rewrite`）且内容仍旧。

## 2. 实现

- [x] 2.1 `CheckFileWatch` 的 `unavailable` 恢复快速路径增加共享内容指纹校验（`file_content_fingerprint` 对比快照 `content_fingerprint()`）。
- [x] 2.2 内容变化或指纹读取失败时进入既有刷新流程，不更新 `ctime` 基线掩盖变化。

## 3. 验证

- [x] 3.1 目标测试先红后绿；既有恢复快速路径单事件测试继续通过。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate` 通过。
- [x] 3.3 `openspec-cn validate fix-watch-unavailable-recovery-content --strict` 通过并归档主规范。
