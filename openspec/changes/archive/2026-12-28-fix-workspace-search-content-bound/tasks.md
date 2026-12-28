# Tasks

## 1. 复现（红）

- [x] 1.1 `host::tests::workspace_search_truncates_oversized_match_content_by_utf8_bytes`：旧实现 12000+ 字节行 `content` 未截断先红。
- [x] 1.2 共享契约单测 `render::tests::clean_and_truncate_line_shared_contract_handles_utf8_crlf_and_marker_toggle`。

## 2. 实现

- [x] 2.1 核心 `render` 公开 `clean_and_truncate_line` 与 10000 字节/标记常量；`prepare_visible_line_text` 复用。
- [x] 2.2 `state::format_view_line` 复用共享函数并引用核心常量；`search_workspace_impl` 匹配行 `content` 接入截断并追加标记。

## 3. 验证

- [x] 3.1 目标测试转绿；`cargo test --workspace`、`cargo check --workspace`、`perf_gate` 通过。
- [x] 3.2 `openspec-cn validate fix-workspace-search-content-bound --strict` 通过并归档主规范。
- [x] 3.3 推送分支、PR CI 与 light E2E 全绿后合并。
