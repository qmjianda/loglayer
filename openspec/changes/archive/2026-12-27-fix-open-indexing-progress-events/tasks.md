# Tasks

## 1. 复现（红）

- [x] 1.1 新增宿主 `open_file_emits_indexing_progress_and_failure_error`；初始缺少 `operationStarted(indexing)` 事件。

## 2. 实现

- [x] 2.1 `validate_log_file_with_progress` 上报 0..85/95% 扫描进度并保持旧函数行为；`Session::open_with_progress` 索引完成后上报 100%。
- [x] 2.2 宿主 `OpenFile` 发出 indexing started/progress；失败/取消/过期提交发出 `operationError(indexing)`。

## 3. 验证

- [x] 3.1 新宿主测试转绿。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
