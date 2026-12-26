# Proposal

## Why

非法日志确认对话框显示「最长连续 {maxInvalidSpan} 字节」，但 `crates/loglayer-core/src/text_validation.rs` 的 `ScanProcessor::emit_invalid` 仅在单次调用的 `count` 上取最大值：

- UTF-8 非法字节逐字节调用 `emit_invalid(offset, 1)`，连续 `\x81\x82\x83` 的 `max_invalid_span` 仍为 1；
- UTF-16 每个孤立代理调用 `emit_invalid(offset, 2)`，连续 3 个孤立代理（6 字节）仍为 2。

因此该字段恒为 1（或 2），与字段语义和 UI 文案不符。

先红：`cargo test -p loglayer-core --lib max_invalid_span` 失败：`\x81\x82\x83` 后接 `\x91\x92\x93\x94` 得到 `max_invalid_span = 1`（期望 4）；UTF-16 连续 3 个孤立代理得到 2（期望 6）。

## What Changes

- `ScanProcessor` 增加连续跨度状态（`invalid_span_len`/`invalid_span_end`）：`emit_invalid` 在 `上一段结束偏移 == 当前起点` 时累加跨度并更新 `max_invalid_span`，不连续时重新开始；`emit_text`/`emit_nul`/ASCII 快速路径重置跨度。
- 流式分块路径的绝对偏移连续性自然保持跨块统计；分块对拍测试继续与整段扫描一致。
- 新增连续非法跨度单测（UTF-8 多段 + UTF-16 连续孤立代理）。

## Capabilities

### Modified Capabilities

- `invalid-log-file-conversion`：`maxInvalidSpan` 反映最长连续非法字节/码元跨度，供确认对话框准确展示。

## Impact

- 核心：`crates/loglayer-core/src/text_validation.rs`
- 协议/前端无变化、不改版本号。
