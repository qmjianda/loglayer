# Design

- **根因**：CRLF 的 `\r` 被当作物理行内容留在原始行切片中，而显示/导出层另行去 CR；两套行内容语义漂移导致匹配/过滤/统计与渲染不一致。
- **共享防线**：`encoding::trim_line_cr(bytes, encoding)` 按编码剥离行尾 CR（UTF-16 LE `\r\0`、BE `\0\r`，其余单字节 `\r`），`SourceFile::line_content_bytes` 委托该函数，`decode_line`/`decode_cow` 统一基于裁剪后的行内容解码。
- **匹配入口**：`LineMatcher::matches_text` 去掉末尾单个 `\r`；`matches_bytes_with_encoding` 先经 `trim_line_cr`；搜索字节快速路径拒绝含 `\r` 的字面量，使其走通用路径并遵循行内容语义；`search_lines_bitmap_with_progress` 匹配前显式取 `line_content_bytes`。
- **受惠入口**：FILTER/有序 TRANSFORM+过滤与层统计使用 `SourceFile::decode_cow`，时间摘要与最大时间戳解析同源；工作区搜索匹配经 `LineMatcher`/`SourceFile` 裁剪且 `content` 由 `decode_line` 返回无 CR 文本。
- **兼容性**：仅去除行尾 CR（CRLF 行终止符残留）；行内 CR 与 LF 纯文本行为不变；`raw_line` 原始字节保持不变（供锚点/字节级契约使用）。
- **验证**：目标测试先红后绿（旧实现 `$` 锚定匹配为空 / 统计为 0 / 工作区搜索为 0 或 content 带 `\r`）；覆盖 UTF-8、UTF-16LE/BE、无 CR、空字节与编码别名边界。
