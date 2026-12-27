# Proposal

## Why

LogLayer 的行索引对 UTF-8/单字节编码按 `\n`、对 UTF-16 按两字节码元换行切分物理行，因此 CRLF 文件的行字节会保留行尾 `\r`（UTF-16 为 `\r\0` / `\0\r`）。显示与导出路径（`format_view_line` / `prepare_visible_line_text`）会先移除 CR，但核心行匹配、层过滤、层统计与工作区搜索直接对未裁剪的行内容做正则/匹配：

- CRLF 日志上用正则 `$` 锚定（如 `ERROR timeout$`、`^ERROR.*$`）返回 0 命中，违反 `search-query-correctness` 与 rg 等价语义；
- 同一行在日志视图即时高亮（基于去 CR 的显示文本）能高亮，但后端匹配计数为 0，违反 `per-tab-search` 前后端语义一致；
- 行尾 `\r` 可被 `\r` 字面量/正则错误命中；
- 工作区搜索返回的匹配行 `content` 带行尾 `\r`。

## What Changes

- 核心 `encoding::trim_line_cr(bytes, encoding)` 统一按编码剥离 CRLF 切分残留的行尾 CR（UTF-8/GBK 等单字节为 `\r`，UTF-16 LE 为 `\r\0`、BE 为 `\0\r`）。
- `SourceFile::line_content_bytes/decode_line/decode_cow` 统一使用该防线；核心 `LineMatcher` 的行文本/行字节匹配入口同步去除行尾 CR，并关闭含 `\r` 字面量的整块快速路径。
- 单文件搜索、FILTER/TRANSFORM 后置过滤、层统计、时间摘要、工作区搜索匹配与返回内容全部复用同一行内容语义。
- 新增先红后绿回归：核心搜索（UTF-8/UTF-16LE CRLF、`$` 锚定、`\r` 不命中）、FILTER 与有序 TRANSFORM+过滤、层统计、宿主工作区搜索（`$` 锚定与 `content` 无 CR）、共享裁剪与 `SourceFile` 读取契约单测。

## Capabilities

### Modified Capabilities

- `search-query-correctness`：新增「CRLF 物理行匹配前移除行尾 CR」Requirement。

## Impact

- 核心：`crates/loglayer-core/src/{encoding,source,search,layers,stats}.rs`（后三者为实现/测试）
- 宿主：`crates/loglayer-local/src/host.rs`（测试，工作区搜索自动复用共享语义）
- 协议/前端/版本号/依赖无变化
