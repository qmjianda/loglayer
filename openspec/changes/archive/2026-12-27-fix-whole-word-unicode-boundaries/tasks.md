# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `search::tests::whole_word_uses_unicode_boundaries_and_encoding_aware_decode`；初始失败：整词搜索仅 `[3]`（期望 `[1,3]`）。
- [x] 1.2 新增 `render::tests::unicode_whole_word_boundaries_match_filter_semantics`；初始失败：`发生ERROR报错` 被错误高亮。
- [x] 1.3 新增 `host::tests::workspace_search_whole_word_uses_unicode_boundaries`；初始失败：工作区搜索仅 `[4]`（期望 `[2,4]`）。

## 2. 实现

- [x] 2.1 `LineMatcher::matches_bytes_with_encoding`：编码安全判定 + UTF-8 字符边界 `utf8_word_before/after` + 非 UTF-8/非 ASCII 行解码后文本匹配。
- [x] 2.2 `search_lines_bitmap` fast_literal 编码/整词安全条件与 UTF-8 边界；逐行路径传源编码。
- [x] 2.3 `render.rs` 复用 `search::is_word_char`；`search_workspace_impl` 传源编码。

## 3. 验证

- [x] 3.1 三组新测试及既有搜索/渲染/工作区测试转绿。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
