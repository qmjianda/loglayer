# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `time_range_custom_format_is_strict_and_invalid_bound_keeps_all_rows`：初始返回 `[0,1,2]`（期望 `[0]`）。
- [x] 1.2 新增 `parse_with_format_is_strict_without_generic_fallback`：初始把 ISO `T` 分隔时间误解析成功。

## 2. 实现

- [x] 2.1 `parse_with_format` 移除自动候选/通用回退，严格按格式解析；转换 `%z`→`%#z`、`%f` 小数语义并保留 `unix`/`%s`。
- [x] 2.2 `TIME_RANGE` 起止边界任一边界解析失败返回 `Ok(None)` 整体 no-op。

## 3. 验证

- [x] 3.1 两个新增测试转绿。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
