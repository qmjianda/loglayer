# Design

- **根因**：行内容清洗/截断契约在渲染（`render.rs::prepare_visible_line_text`）与宿主导出/渲染行读取（`state.rs::format_view_line`）各有一份实现，工作区搜索结果 `content` 直接使用 `decode_line`，未接入共享契约，超长行响应无界且三条展示路径语义漂移。
- **共享防线**：核心 `render` 新增公开 `clean_and_truncate_line(raw, max_bytes, mark_truncated)` 与 `VIEW_LINE_MAX_BYTES = 10_000`/`VIEW_LINE_TRUNCATED_MARKER = "... [truncated]"`。该函数负责移除 CR、将行内 LF 替换为空格、按 UTF-8 字符边界截断到字节上限并按需追加标记（不做 Transform）。
- **入口统一**：
  - `render::prepare_visible_line_text` 调用共享函数后应用 Transform；
  - `state::format_view_line` 改为调用共享函数后应用 Transform（`RENDER_LINE_MAX_BYTES` 引用核心常量，删除本地重复常量/截断逻辑）；
  - `host.rs::search_workspace_impl` 对 `source.decode_line(bytes)` 结果调用共享函数（10000 字节 + 标记），保持行首 BOM/短行原样。
- **不变**：工作区搜索仍对原始行（未应用 Transform）匹配并返回原始解码行内容；`max_results`/`truncated`、gzip 解压、编码与文件枚举语义不变；`decode_line` 仍保留 CRLF 行尾裁剪。
- **验证**：先红测试证明旧实现返回 12000+ 字节未截断内容；修复后许可测试与全量门禁、perf_gate 通过。
