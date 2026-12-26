# Proposal

## Why

整词匹配（`wholeWord`）在原生引擎不同路径使用不同词边界定义，导致同一行在搜索、过滤与高亮间结果不一致：

1. **搜索字节快路径**：`LineMatcher::matches_bytes` 与 `search_lines_bitmap` 的 `fast_literal` 路径用 `is_word_byte`（任何 `>=0x80` 字节都算词字符）判断边界。UTF-8 全角标点 `，ERROR！` 的最后一个字节 `0x8C`/`0x81` 被当作词字符，搜索整词 `ERROR` 不命中；而 `matches_text`（FILTER 图层）按 Unicode 字符判断，全角标点不是词字符，能命中。
2. **渲染边界**：`render.rs` 的 `is_word_char` 只认 ASCII 字母数字与 `_`，中文 `发生ERROR报错` 中的 `ERROR` 被错误高亮为整词，与 FILTER/search 的 Unicode 词边界语义相反（搜索不命中但高亮命中，违反 `per-tab-search`「搜索/计数/高亮使用同一配置结果一致」）。
3. **多编码解码**：GBK/Big5/Shift_JIS 等非 UTF-8 单/多字节编码直接按原始字节跑 ASCII 查询/整词判断，高字节尾字节会被误判为词字符（甚至 ASCII 查询可能命中多字节字符尾字节），未按解码后文本语义匹配；`search_workspace_impl` 直接调用 `matches_bytes` 同样受影响。

先红：
- `search::tests::whole_word_uses_unicode_boundaries_and_encoding_aware_decode` 初始失败：UTF-8 文件 `发生ERROR报错 / ，ERROR！ / ERROR_CODE / ERROR plain` 整词搜索结果仅 `[3]`（期望 `[1,3]`）。
- `render::tests::unicode_whole_word_boundaries_match_filter_semantics` 初始失败：`发生ERROR报错` 产生 ERROR 高亮段（期望无段）。
- `host::tests::workspace_search_whole_word_uses_unicode_boundaries` 初始失败：工作区整词搜索仅命中第 4 行（期望 `[2,4]`）。

## What Changes

- 新增 `LineMatcher::matches_bytes_with_encoding(bytes, ascii_compatible, encoding)`：仅在安全场景（UTF-8、全 ASCII 行、单字节西文编码非整词）使用字节正则；其他情况（GBK 等多字节编码、非 ASCII 单字节整词、UTF-16）用 `encoding::decode_cow` 解码后走 `matches_text`；UTF-8 整词用 UTF-8 字符边界辅助函数 `utf8_word_before/after`（基于 `search::is_word_char`）替代 `is_word_byte`。
- `search_lines_bitmap` 的 `fast_literal` 仅对编码安全且（整词时仅 UTF-8）启用；整词边界改 UTF-8 字符检查，逐行路径传源编码。
- `render.rs` 删除 ASCII 版 `is_word_char`，统一复用 `search::is_word_char`（Unicode alphanumeric + `_`），使 HIGHLIGHT/ROWTINT/LEVEL 整词高亮与过滤/搜索一致。
- `search_workspace_impl` 逐行匹配改传源编码，保证工作区搜索与单文件搜索/过滤一致。
- 新增三组先红测试覆盖 UTF-8 中文/全角标点、GBK 解码整词与工作区搜索。

## Capabilities

### Modified Capabilities

- `per-tab-search`：整词边界在搜索（含工作区搜索与多编码）、过滤与行内高亮间统一为 Unicode 词字符语义。

## Impact

- 核心：`crates/loglayer-core/src/search.rs`、`crates/loglayer-core/src/render.rs`
- 宿主：`crates/loglayer-local/src/host.rs`
- 协议/前端无变化、不改版本号。
