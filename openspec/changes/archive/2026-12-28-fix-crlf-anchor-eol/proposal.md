# Proposal

## Why

- `anchor_for_line` 与宿主 `Session::anchor_for_line` 直接使用 `line_byte_range` 原始字节切片作为引文，CRLF 文件的引文与上下文包含行尾 `\r`，与全仓统一行内容语义（不含换行与残留 CR）不一致。
- 当文件在 CRLF 与 LF 之间归一化（跨平台检出/编辑器保存）或头部插入新行时，含 `\r` 的引文与上下文无法匹配，书签锚点被误判 `Dangling`；重复行消歧与空行锚点同样因上下文 EOL 表示不同而失败，旧版已持久化锚点（引文含尾 `\r`）也受影响。
- 宿主 `state.rs` 中行锚点创建逻辑与核心 `anchor_for_line` 重复实现，修复需收敛到同一防线避免再次漂移。

## What Changes

- 核心 `anchor_for_line` 改用共享 `SourceFile::line_content_bytes` 裁剪行尾 CR（支持 UTF-8/GBK/UTF-16 LE/BE）；宿主 `Session::anchor_for_line` 与 `bookmarks_dto` 缺失锚点补齐统一委托核心实现，删除重复原始切片创建。
- `resolve_anchor` 兼容旧锚点尾 CR 引文（搜索时去除尾行尾 CR，空引文回落空行解析），上下文比较与空行重定位按 EOL 归一化（CRLF/LF 及 UTF-16 LE/BE）匹配，同时保持无界文件 O(上下文长度) 内存（不整文件复制）。
- 新增先红后绿核心/宿主回归：CRLF 引文、头部插入、CRLF⇄LF 归一化、重复行上下文消歧、空行、旧持久化锚点与 UTF-16 行锚点；更新 OpenSpec 主规范并归档。

## Capabilities

### Modified Capabilities

- `incremental-file-watch-tail`：新增书签行锚点统一行内容语义与跨 EOL 归一化重定位要求。

## Impact

- 仅核心 `crates/loglayer-core/src/anchor.rs`、宿主 `crates/loglayer-local/src/state.rs`、宿主回归测试与 OpenSpec；协议/前端/README/HelpPanel/版本号/依赖无变化。
