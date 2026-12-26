# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `export_view::tests::line_content_contract_strips_crlf_truncates_render_and_limits_preview_bytes`；初始失败：渲染行返回完整 12001 字节 `x...x\r`（期望 10000 字节 + `... [truncated]`）。

## 2. 实现

- [x] 2.1 `state.rs` 新增 `format_view_line` / `view_line_text`：移除 CR、按 UTF-8 边界字节截断（可选标记）、应用 Transform。
- [x] 2.2 `read_visible_lines`、`search_results_page`、`read_lines_by_indices` 与 `ExportSnapshot::rows_window` 复用统一函数；保留无过滤窗口顺序读取。

## 3. 验证

- [x] 3.1 新测试转绿；既有导出/渲染/持久化测试通过。
- [ ] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
