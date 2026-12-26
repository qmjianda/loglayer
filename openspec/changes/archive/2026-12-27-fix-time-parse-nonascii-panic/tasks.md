# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `time::tests::non_ascii_text_never_panics_time_parsing`；初始失败：`time.rs:31` 报 `start byte index 1 is not a char boundary; it is inside '中'`。

## 2. 实现

- [x] 2.1 重写 `parse_offset` 为纯字节检查 `Z`/`±HH:MM`/`±HHMM`，仅在确认 ASCII 后缀后切片。
- [x] 2.2 修正 `time_index::time_format_key` 过时注释。

## 3. 验证

- [x] 3.1 新测试转绿，既有时间解析/时区测试保持通过。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
