# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `watch::tests::larger_same_inode_rewrite_rebuilds_instead_of_appending_stale_index`：70KB 日志同 inode 改写为更大不同内容；初始失败 `change == "append"`（期望 `rewrite`）。

## 2. 实现

- [x] 2.1 `SourceFile` 记录内容采样指纹（≤512KiB 全量 SHA-256；大文件首尾 16KiB + 32 个均匀 16KiB 窗口），覆盖 `open` / `from_memory` / `cutoff_view` / `open_incremental` 新版本。
- [x] 2.2 `open_incremental` 用旧 size 前缀重算指纹，不一致返回 `CoreError::AppendConflict`，不调用 `LineIndex::extend`。
- [x] 2.3 `compute_refresh` 捕获 `AppendConflict` → `change = "rewrite"` + `open_full` 全量重建；`map_core_error` 映射 `AppendConflict`。
- [x] 2.4 核心单测 `incremental_open_rejects_in_place_rewritten_prefix` 验证增量入口直接拒绝改写前缀。

## 3. 验证

- [x] 3.1 新回归测试、核心 `source` 测试与既有增量追加测试转绿。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace` 通过；`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
