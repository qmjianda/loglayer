# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `text_validation::tests::max_invalid_span_tracks_longest_consecutive_invalid_run`；初始失败：UTF-8 连续非法字节 `max_invalid_span = 1`（期望 4）、UTF-16 连续孤立代理 2（期望 6）。

## 2. 实现

- [x] 2.1 `ScanProcessor` 增加 `invalid_span_len`/`invalid_span_end`，`emit_invalid` 按相邻偏移累计跨度并更新 `max_invalid_span`。
- [x] 2.2 `emit_text`/`emit_nul`/`apply_ascii_plain` 重置跨度；分块流式路径偏移连续性保持跨块累计。

## 3. 验证

- [x] 3.1 新跨度测试与既有分块对拍/转换测试转绿。
- [ ] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
