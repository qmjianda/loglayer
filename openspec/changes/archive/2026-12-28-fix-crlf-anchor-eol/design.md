# Design

- **根因归类**：「行锚点创建直接使用含 CR 的原始行切片而非统一行内容字节；锚点解析按原始字节严格比较引文/上下文，EOL 表示变化（CRLF⇄LF）即误判悬空」+「核心与宿主重复实现行锚点创建」。
- **共享防线**：
  - 核心 `anchor_for_line` 唯一负责行锚点创建：`SourceFile::line_content_bytes` 按当前编码裁剪行尾 CR 后再 `anchor_for_range`；宿主 `Session::anchor_for_line` 与 `bookmarks_dto` 缺失锚点补齐全部委托它，不再直接 `line_byte_range + anchor_for_range`。
  - 核心 `resolve_anchor`：引文搜索前去除尾部行尾 CR（兼容旧持久化锚点，UTF-8/GBK 单字节与 UTF-16 LE/BE 码元），去除后为空则回落空行锚点逻辑；上下文相等判定统一经 `normalize_context`（CRLF→LF，含 UTF-16 LE/BE，并丢弃截断在 CRLF 中间时残留的尾 CR）。
  - 空行重定位在原始数据上按原始/归一化 LF/CRLF 变体搜索（`to_crlf_eol`），候选去重并保留 256 候选上限，不复制整文件，维持大文件内存有界；前上下文比较按归一化后缀匹配并支持 UTF-16 换行码元。
- **全仓扫描结论**：
  - `rg "line_byte_range\("` 生产调用仅核心 `anchor_for_line`、宿主 `State::anchor_for_line`/`bookmarks_dto` 三处（均已收敛到核心实现）；其余 `line_content_bytes`/`trim_line_cr` 入口（搜索/过滤/统计/渲染/导出/工作区搜索）已在轮 13/14/87 统一，不再残留含 CR 行内容。
  - `rg "anchor_for_range|resolve_anchor|anchor_for_line"` 确认锚点创建/解析入口唯一；协议 `ContentAnchor` 字段与旧 JSON 兼容无需变更。
- **不改变**：证据摘录 `evidence_for_range`/`verify_evidence` 语义、非 UTF-8 原始字节字段与持久化格式、书签索引/重定位寻址逻辑、悬空判定（真实内容变化仍 Dangling）、协议/前端/文档/版本号。
