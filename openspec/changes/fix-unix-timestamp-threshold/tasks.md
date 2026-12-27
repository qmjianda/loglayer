# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `parse_with_format_unix_treats_twelve_digit_values_below_1e12_as_seconds`；初始 12 位整数返回 `1975-05-28T17:51:04.512`（期望 `7373-12-04T19:15:12`）。

## 2. 实现

- [x] 2.1 `parse_unix_text` 毫秒判定由 `digits.len() >= 12` 改为 `raw > 1_000_000_000_000`。

## 3. 验证

- [x] 3.1 目标测试转绿，既有 unix/%s 小数秒与 10/13 位测试通过。
- [x] 3.2 `cargo test --workspace`（208 passed）、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
