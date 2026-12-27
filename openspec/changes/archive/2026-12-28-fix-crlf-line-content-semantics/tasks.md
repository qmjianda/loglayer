# Tasks

## 1. 复现（红）

- [x] 1.1 `search::tests::crlf_line_endings_do_not_leak_cr_into_search_matching`：旧实现 `ERROR alpha$` 返回空（期望 `[0]`）先红。
- [x] 1.2 `layers::tests::crlf_filter_and_ordered_transform_match_without_trailing_cr`：旧实现 FILTER 正则为空先红。
- [x] 1.3 `stats::tests::stats_match_crlf_lines_with_anchored_regex`：旧实现统计计数为 0 先红。
- [x] 1.4 `host::tests::workspace_search_crlf_matches_anchored_regex_and_strips_trailing_cr`：旧实现 `^ERROR timeout$` 命中 0 先红。

## 2. 实现

- [x] 2.1 新增 `encoding::trim_line_cr` 共享防线并在 `SourceFile::line_content_bytes/decode_line/decode_cow` 接入。
- [x] 2.2 `LineMatcher::matches_text/matches_bytes_with_encoding` 与搜索行字节路径统一去除行尾 CR，快速路径排除含 `\r` 字面量。
- [x] 2.3 工作区搜索通过共享语义匹配并返回无 CR 的 `content`；补充 `encoding`/`source` 边界与读取契约单测。

## 3. 验证

- [x] 3.1 目标测试转绿；`cargo test --workspace`、`cargo check --workspace`、`perf_gate` 通过。
- [x] 3.2 `openspec-cn validate fix-crlf-line-content-semantics --strict` 通过并归档主规范。
- [x] 3.3 推送分支、PR CI 与 light E2E 全绿后合并。
