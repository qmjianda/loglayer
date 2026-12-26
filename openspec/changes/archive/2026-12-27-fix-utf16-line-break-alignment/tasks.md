# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `source::tests::utf16_line_breaks_must_be_code_unit_aligned`；初始失败：UTF-16BE 行数为 3（期望 2）。

## 2. 实现

- [x] 2.1 `find_break` 两字节分隔符按 2 字节对齐步进查找，奇数起始偏移对齐到下一偶数偏移。

## 3. 验证

- [x] 3.1 新测试（BE/LE 伪换行）与既有 `utf16_and_gbk_line_indexing`、chunk 边界测试通过。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
