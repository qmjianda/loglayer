# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `time::tests::parse_with_format_unix_accepts_fractional_seconds`；初始 `1705314645.123` 解析为 `None`。

## 2. 实现

- [x] 2.1 新增 `parse_unix_flexible`（整数精确路径 + 小数 `f64` 秒、`>1e12` 毫秒折算、微秒取整、有限性校验）。
- [x] 2.2 `parse_with_format` 的 `unix`/`%s` 分支改用 `parse_unix_flexible`。

## 3. 验证

- [x] 3.1 新测试转绿（含 `%s`、13 位毫秒小数、非法文本、整数回归）。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
