# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `watch::tests::pure_append_extends_time_summaries_and_touched_last_line_clears`；初始失败：预置 `"auto"` 摘要后纯追加刷新使缓存清空（期望保留且与全量重建一致）；补全末行场景验证清空。

## 2. 实现

- [x] 2.1 `time_index.rs` 提取 `summarize_range` 并新增 `extend_chunk_time_summaries`（前缀对齐校验、旧末块起并行重算、失败回退全量构建）。
- [x] 2.2 `WatchRefresh` 增加 `touched_last_line`；`try_commit_refresh` 对纯追加保留/扩展各格式摘要，`touched_last_line` 或非追加清空。

## 3. 验证

- [x] 3.1 新测试与既有时间摘要/监视测试转绿。
- [ ] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
