# Design

- **根因**：文件级 BOM 跳过与逐行解码共用同一个 `decode_cow` 函数；`decode_cow` 每次调用都检查并剥离 BOM 字节，而 `SourceFile` 已将行切片起始于文件 BOM 之后，导致行内容中的 `U+FEFF` 被二次剥离（匹配/显示/统计/导出语义漂移）。
- **共享防线**：`encoding::decode_cow` 不再剥离 BOM，只按编码解码（UTF-8 走 `from_utf8_lossy`，其余走 `decode_without_bom_handling`），与旧 Python `bytes.decode(codec)` 一致；`decode_bytes` 复用同一语义。文件级 BOM 继续由 `LineIndex::build`/`extends` 的 `bom_length` 只在文件起点跳过。
- **受惠入口**：`SourceFile::decode_line/decode_cow`（`read_physical`/窗口/渲染/导出/书签预览/时间摘要/过滤/统计）与 `LineMatcher::matches_bytes_with_encoding`（单文件搜索/工作区搜索）全部自动复用；工作区搜索 `content` 经 `decode_line` 同步修复。
- **不改变**：`trim_line_cr` 行尾 CR 语义、`raw_line` 原始字节、`LineIndex` 文件起点 BOM 跳过、文本校验/转换的文件起点 BOM 处理（`first_output`/`verify_derived_output`）。
- **验证**：先红 6 条测试（旧实现解码/读取/搜索/FILTER/统计/工作区搜索均丢失行首 `U+FEFF`）→ 修复后全绿；全量 `cargo test --workspace`、`cargo check --workspace`、`perf_gate` 通过。
