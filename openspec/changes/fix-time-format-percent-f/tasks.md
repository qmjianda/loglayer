# Tasks

## 1. 复现（红）

- [x] 1.1 新增核心 `parse_with_format_percent_f_matches_python_microseconds`；初始 7 位小数返回 `Some(...123456700)`（期望 `None`）。
- [x] 1.2 新增 TIME_RANGE 图层测试 `time_range_percent_f_uses_python_microsecond_semantics`。

## 2. 实现

- [x] 2.1 替换 `translate_python_format` 为缓存的 `FormatPlan`：`%f`→`%6f`、`%z`→`%#z`、保留字面分隔符。
- [x] 2.2 Python 指令正则定位 1..6 位 `%f` 捕获并右补零到 6 位，再严格解析；无 `%f` 路径保持不变。

## 3. 验证

- [x] 3.1 新测试转绿且既有 time/layers 测试通过。
- [x] 3.2 `cargo test --workspace`（205 passed）、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
