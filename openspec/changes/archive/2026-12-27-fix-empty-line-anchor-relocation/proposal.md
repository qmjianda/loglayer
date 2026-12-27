# Proposal

## Why

锚点解析约定：原字节范围内容哈希一致才 `Exact`，否则按引文/上下文重定位，找不到或歧义则 `Dangling`。空行书签的锚点为空字节范围（`start == end`，`quote`/`quote_raw` 为空，`quote_hash = hash(b"")`）。`resolve_anchor` 的 `Exact` 分支仅比较 `content_hash(data[start..end]) == quote_hash`：对任意合法空切片，哈希恒等于空内容哈希，导致空行锚点永远命中 `Exact`，完全绕过了重定位/悬空逻辑：

- 文件头插入新行后，空行书签仍返回旧字节偏移 `Exact`（旧偏移落在新插入内容中），`GetBookmarks` 映射到错误物理行（如插入 header 后空行应到第 2 行，实际仍停在第 1 行并被认为精确命中）；
- 空行被非空内容替换/文件轮转后也不会变为 `Dangling`，违反「轮转后相同行号出现不同内容不得静默标记原书签」。

先红：新增核心测试 `empty_line_anchor_relocates_instead_of_matching_stale_empty_slice`；`resolve_anchor(b"header\nalpha\n\nomega\n", anchor_for_range(b"alpha\n\nomega\n", 6, 6))` 初始返回 `Exact { byte_start: 6, byte_end: 6 }`（期望 `Relocated { byte_start: 13, byte_end: 13 }`）。

## What Changes

- `resolve_anchor` 对空引文锚点走专用 `resolve_empty_line_anchor`：
  - `Exact` 需同时校验原偏移前后上下文（前上下文允许后缀匹配以容忍文件头插入，后上下文要求前缀匹配以容忍尾部追加）；
  - 否则以原锚点后上下文原始字节为线索查找候选空行位置，并用前上下文后缀校验（文件起始空行要求前一字节为换行/行首），唯一候选返回 `Relocated { pos, pos }`，多个候选或找不到返回 `Dangling`；
- 非空引文锚点逻辑保持不变；新增核心单测覆盖 Exact→Relocated→Dangling，宿主端到端测试 `empty_line_bookmark_relocates_after_head_insert` 验证 HEADER 插入后 `GetBookmarks` 返回 `lineIndex=2` 且 `dangling=false`。

## Capabilities

### Modified Capabilities

- `incremental-file-watch-tail`：空行内容锚点不得因空切片哈希恒等而停留在旧偏移；头插后按上下文重定位到新空行，内容被替换时悬空。

## Impact

- 核心引擎：`crates/loglayer-core/src/anchor.rs`
- 宿主测试：`crates/loglayer-local/src/host.rs`
- 无协议/前端变化、不改版本号。
