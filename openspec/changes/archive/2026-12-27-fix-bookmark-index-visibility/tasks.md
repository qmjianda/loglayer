# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `host::tests::bookmark_index_visibility_and_validation_hide_dirty_entries`；初始失败：`FileInfo.bookmarks` 包含越界条目 `99`（返回 2 条，期望仅有效行 `1`）。

## 2. 实现

- [x] 2.1 `Session::valid_bookmark_index` 统一校验 `0 <= idx < line_count`（空文件无合法索引）。
- [x] 2.2 `bookmarks_dto` 过滤越界条目；`ToggleBookmark` / `UpdateBookmarkComment` 复用校验。

## 3. 验证

- [x] 3.1 新测试转绿（含脏数据恢复、越界注释更新不持久化、空文件 toggle 拒绝）。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
