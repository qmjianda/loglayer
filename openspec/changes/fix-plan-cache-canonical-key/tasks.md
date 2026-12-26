# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `host::tests::plan_cache_reuses_result_across_ui_metadata_changes`；初始失败：仅改 UI 元数据后 `computed == 2`（期望 1）。

## 2. 实现

- [x] 2.1 `state.rs` 新增递归键排序 `canonical_json` 与 `canonical_layers_key`（type/enabled/config）。
- [x] 2.2 `plan_cache_key` 接收 `&[LayerSpec]` 并哈希规范化键；`host::spawn_plan_job` 切换调用。

## 3. 验证

- [x] 3.1 宿主缓存命中测试与规范化键单测转绿。
- [ ] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
