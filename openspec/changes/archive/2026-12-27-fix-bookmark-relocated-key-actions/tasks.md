# Tasks

## 1. 复现（红）

- [x] 1.1 新增宿主 `relocated_bookmark_old_key_actions_do_not_target_relocated_entry`；初始旧键行号更新注释命中已重定位书签（注释变 `"wrong"`）。

## 2. 实现

- [x] 2.1 `bookmark_key_for_line` 直接键仅在其解析行号等于请求行号时命中。
- [x] 2.2 新增 `prepare_bookmark_insert` 迁移冲突的已重定位书签；`ToggleBookmark` 插入前调用，失败时不改动书签。

## 3. 验证

- [x] 3.1 新测试转绿且既有重定位书签操作测试通过。
- [x] 3.2 变基最新 main 后 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
