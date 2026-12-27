# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `plan::tests::filter_mode_matches_exclude_layer_hidden_hits`；初始 `matches=[1,3,5]`（期望空集）。

## 2. 实现

- [x] 2.1 `PlanResult::from_parts` 过滤模式令 `matches` 与 `visible` 共享 `base ∩ raw_matches`，高亮模式不变。

## 3. 验证

- [x] 3.1 新测试转绿且核心既有 plan 测试通过。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
