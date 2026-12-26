# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `time_index::tests::fast_timestamp_extraction_accepts_whitespace_runs_and_resyncs_after_digit_prefix`；初始失败：多空格行在 auto 下返回 1900 年时间-only。

## 2. 实现

- [x] 2.1 `fast_parse_date_time_at` 支持 `\s+` 分隔（iso 仍仅 `T`）；`fast_parse_us_at` 同步支持。
- [x] 2.2 快速扫描器按模式所需位数从数字串尾部回退起点（年份/月份/小时），保持未锚定正则语义与 O(n) 扫描。

## 3. 验证

- [x] 3.1 新测试转绿。
- [ ] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
