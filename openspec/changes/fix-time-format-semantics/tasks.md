# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `time_index::tests::time_format_restricts_timestamp_patterns` 与 `layers::tests::time_range_filter_honors_time_format_selection`；初始失败：`iso` 模式把标准格式行解析为时间戳、图层可见行 `[0,1,2]`（期望 `[0]`）。

## 2. 实现

- [x] 2.1 `time_format_key` 区分 `iso`/`standard`/`unix`/`auto`；`parse_time_for_filter` 按模式分发；块时间摘要 `build_chunk_time_summaries_with_progress`/`extend_chunk_time_summaries` 使用同一归一化键。
- [x] 2.2 `time.rs`：`fast_parse_date_time_at` 支持强制分隔符与是否解析时区；新增 `extract_iso_timestamp_fast`/`extract_standard_timestamp_fast`。

## 3. 验证

- [x] 3.1 新测试与既有时间/时间索引/块摘要对拍测试转绿。
- [ ] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
