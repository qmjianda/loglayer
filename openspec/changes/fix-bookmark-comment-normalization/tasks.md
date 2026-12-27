# Tasks

## 1. 复现（红）

- [x] 1.1 新增宿主 `bookmark_restore_normalizes_non_string_comments_to_empty`；初始 `GetBookmarks` 返回 `[]`（期望 3 条注释归一）。

## 2. 实现

- [x] 2.1 `load_bookmarks_for_root` 对合法 u64 键用 `v.as_str().unwrap_or("")` 归一注释并保留条目。

## 3. 验证

- [x] 3.1 新测试转绿且既有脏书签过滤测试通过。
- [x] 3.2 变基最新 main 后 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
