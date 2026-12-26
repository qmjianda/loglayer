# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `host::tests::relocated_bookmark_actions_target_resolved_line`；初始失败：重定位行 2 更新注释返回 `""`（期望 `"note"`）。

## 2. 实现

- [x] 2.1 `Session::resolved_bookmark_line` / `bookmark_key_for_line` 锚点解析映射。
- [x] 2.2 `ToggleBookmark`/`UpdateBookmarkComment` 使用映射键；`bookmark_nearest_visual` 按解析行排序去重。

## 3. 验证

- [x] 3.1 新测试（重定位→注释更新不新增项→toggle 清空）转绿；既有锚点/书签测试通过。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
