# Proposal

## Why

`encoding::decode_cow`（以及经它实现的 `decode_bytes`）在每次解码前都会剥离编码 BOM。但 `LineIndex`/`SourceFile` 已在建索引时只在文件起点跳过 BOM；逐行解码看到的是行内容片段，再次剥离会把行首合法 `U+FEFF` 字符静默吞掉：

- 合并/拼接带 BOM 的日志分段（后续分段首行以 BOM 开头）或文件开头存在双重 BOM 时，行首字符丢失，违反 `native-log-engine`「多编码结果一致」与旧 Python `bytes.decode` 参考语义；
- 同一行在 UTF-8 搜索字节快路径（保留 BOM 字节）与显示/FILTER/统计/工作区搜索 `content`（剥离 BOM 后的文本）之间语义不一致，正则 `^\u{feff}ERROR` 在过滤与统计中返回 0 命中；
- UTF-16 LE/BE 行首 `U+FEFF` 码元（字节恰为 BOM 序列）同样被剥离，渲染/书签预览/导出内容损坏。

## What Changes

- 移除 `encoding::decode_cow` 的 BOM 剥离，使 `decode_bytes`/`decode_cow` 与旧 Python `decode_bytes` 一致（只解码，不修改内容）；文件级 BOM 仍仅由 `LineIndex::build`/`SourceFile` 在文件起点通过 `bom_length` 跳过。
- `SourceFile::decode_line/decode_cow`、`LineMatcher::matches_bytes_with_encoding`、单文件搜索、FILTER/有序 TRANSFORM、层统计、时间摘要、工作区搜索内容与渲染/导出路径全部经共享解码自动一致。
- 新增先红后绿回归：解码器保留 BOM、`SourceFile` 仅跳过文件起点 BOM（UTF-8/UTF-16 LE/BE、双重 BOM）、搜索字节/文本一致（UTF-8/UTF-16LE）、FILTER/TRANSFORM、层统计、宿主工作区搜索返回内容。

## Capabilities

### Modified Capabilities

- `line-content-view`：新增「物理行行首 BOM 字符作为内容保留」Requirement。

## Impact

- 核心：`crates/loglayer-core/src/{encoding,source,search,layers,stats}.rs`（source/search/layers/stats 为测试，修复集中在 `encoding.rs`）
- 宿主：`crates/loglayer-local/src/host.rs`（测试，工作区搜索经共享解码自动受益）
- 协议/前端/版本号/依赖无变化
