# Tasks

## 1. 复现（红）

- [x] 1.1 新增核心 `auto_timestamp_fast_parser_keeps_builtin_format_priority`；初始 US 优先返回 10:00（期望 Standard 12:00）。

## 2. 实现

- [x] 2.1 `extract_auto_timestamp_fast` 按类别收集候选并按 ISO > Standard > US > time-only > Unix 返回；ISO 命中即返回。

## 3. 验证

- [x] 3.1 新测试及 time:: 全部测试通过（含既有 timezone_offsets_match_reference_parser）。
- [x] 3.2 `cargo test --workspace`（213 passed）、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
