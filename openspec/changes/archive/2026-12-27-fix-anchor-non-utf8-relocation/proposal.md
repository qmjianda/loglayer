# Proposal

## Why

内容锚点 `AnchorRecord` 用 `String::from_utf8_lossy` 生成 `quote`/`context_before`/`context_after`，`resolve_anchor` 重定位时直接搜索 `anchor.quote.as_bytes()`：

- 对非 UTF-8 日志（GBK/GB18030/Big5/Shift_JIS/UTF-16 等），原始字节被替换为 U+FFFD，重定位搜索永远匹配不到原始字节流；文件头插入后书签锚点被判为 `Dangling`，不会重定位到原内容行（GBK/UTF-16 日志书签重定位失效）。
- 上下文匹配同样基于有损文本，重复行的上下文消歧失效。
- 违反 `incremental-file-watch-tail`「刷新保持当前分析条件一致」：未受追加影响的书签应继续指向原物理行；以及锚点注入规范「内容被替换或移动时仅在引文/上下文匹配时重定位，否则悬空」——非 UTF-8 内容实际可匹配却被误判悬空。

先红：新增核心测试 `anchor::tests::non_utf8_anchor_relocates_using_raw_quote_and_context`：对含非法 UTF-8 原始字节的两处相同引文锚定第二处并在文件头插入后，当前返回 `Dangling`（期望 `Relocated` 且上下文选中第二处）。

## What Changes

- `AnchorRecord` 增加 `quote_raw`/`context_before_raw`/`context_after_raw` 原始字节；`anchor_for_range` 保存原始切片，`resolve_anchor` 用原始字节搜索与匹配上下文（旧锚点缺省回退 `quote`/context 文本字节）。
- `ContentAnchor` 增加可选 `quote_raw_hex`/`context_before_raw_hex`/`context_after_raw_hex`（`serde(default, skip_serializing_if)`）；仅当对应字节非合法 UTF-8 时序列化十六进制，UTF-8 源不增加持久化体积；旧锚点 JSON 仍可反序列化。
- 宿主 `state.rs` 协议映射编解码十六进制；`protocol:generate` 同步生成前端类型（兼容可选字段）。
- 新增宿主测试 `non_utf8_bookmark_anchor_relocates_after_head_insert_and_restart`：GBK 日志加书签 → 头部插入 GBK 行 → `CheckFileWatch` 后书签 `lineIndex=2` 且非悬空 → 重启宿主从工作区文档恢复仍重定位。

## Capabilities

### Modified Capabilities

- `incremental-file-watch-tail`：非 UTF-8 源的书签锚点按原始字节/上下文重定位，并可与工作区持久化往返。

## Impact

- 核心：`crates/loglayer-core/src/anchor.rs`
- 协议：`crates/loglayer-protocol/src/domain.rs` + 生成的 `frontend/src/generated/rpc/ContentAnchor.ts`
- 宿主：`crates/loglayer-local/src/state.rs`、`crates/loglayer-local/src/host.rs`
- 不改版本号。
