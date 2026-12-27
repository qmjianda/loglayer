# Tasks

## 1. 复现（红）

- [x] 1.1 `encoding::tests::decode_preserves_embedded_bom_characters`：旧实现 `decode_bytes`/`decode_cow` 剥离行首 `U+FEFF` 先红。
- [x] 1.2 `source::tests::file_bom_is_skipped_only_at_file_start_and_line_bom_is_content`：旧实现中间行/UTF-16 行首 BOM 被剥离先红。
- [x] 1.3 `search::tests::search_preserves_line_leading_bom_bytes_and_text_consistently`：旧实现 UTF-16 搜索返回空且字节/文本语义不一致先红。
- [x] 1.4 `layers::tests::line_leading_bom_is_content_for_filter_and_transform`：旧实现 FILTER/TRANSFORM 不命中先红。
- [x] 1.5 `stats::tests::stats_preserve_line_leading_bom_for_matching`：旧实现统计计数为 0 先红。
- [x] 1.6 `host::tests::workspace_search_preserves_line_leading_bom_in_content`：旧实现返回 `content` 缺失行首 BOM 先红。

## 2. 实现

- [x] 2.1 移除 `encoding::decode_cow` 的 BOM 二次剥离并补充契约注释；文件级 BOM 仍由 `LineIndex` 仅跳过起点。
- [x] 2.2 确认所有行内容解码/匹配/统计/工作区搜索/渲染/导出入口经共享防线自动一致；补 UTF-8/UTF-16 LE/BE 与边界回归。

## 3. 验证

- [x] 3.1 目标测试转绿；`cargo test --workspace`、`cargo check --workspace`、`perf_gate` 通过。
- [x] 3.2 `openspec-cn validate fix-line-bom-decode --strict` 通过并归档主规范。
- [x] 3.3 推送分支、PR CI 与 light E2E 全绿后合并。
