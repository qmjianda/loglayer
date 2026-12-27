# Tasks

## 1. 复现（红）

- [x] 1.1 `watch::tests::small_file_larger_inplace_rewrite_is_rewrite_not_append`：旧代码小文件同 inode 重写为更大内容得到 `change="append"` 失败。
- [x] 1.2 `host::tests::check_file_watch_small_larger_rewrite_is_rewrite_not_append`：旧代码 `CheckFileWatch` 返回 `change="append"` 失败。
- [x] 1.3 运行目标测试确认两条均先红失败。

## 2. 实现

- [x] 2.1 核心新增共享 `content_prefix_matches` 与 `SourceFile::prefix_matches_fingerprint`，`open_incremental` 复用。
- [x] 2.2 `compute_refresh` 对小文件全量重开及非 `AppendConflict` 回退接入前缀指纹校验，前缀变化归类为 `rewrite`。
- [x] 2.3 新增核心 `prefix_fingerprint_matches_shared_guard_and_rejects_short_or_changed` 边界测试。

## 3. 验证

- [x] 3.1 目标测试转绿；`cargo test --workspace`、`cargo check --workspace`、`perf_gate` 通过。
- [x] 3.2 `openspec-cn validate fix-small-file-rewrite-classification --strict` 通过并归档主规范。
- [x] 3.3 推送分支、PR CI 与 light E2E 全绿后合并。
