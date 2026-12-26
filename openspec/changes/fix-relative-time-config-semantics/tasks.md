# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `layers::tests::relative_time_invalid_config_noop_and_exclude_older_false_keeps_all`；初始失败：`unit=weeks` 返回可见行 `[]`（期望全部 `[0,1,2]`）；附带覆盖非法值/anchor、exclude_older=false 与缺省默认值。

## 2. 实现

- [x] 2.1 重写 `compile_condition` 的 `RELATIVE_TIME_FILTER` 配置解析：缺省/Null 默认（now/hours/1），非法 unit/value/anchor 与溢出返回 `Ok(None)` no-op，`exclude_older=false` 直接无过滤条件。
- [x] 2.2 `relative_matches`：`exclude_older=false` 返回 true；`exclude_older=true` 缺失时间戳返回 false，其余 `ts >= cutoff`。

## 3. 验证

- [x] 3.1 新测试与既有相对时间/图层/计划测试转绿。
- [ ] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
