# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `plan_cache_reuses_result_across_render_layer_changes` 与规范化键断言；初始失败：渲染层变化后 `computed == 2`，键包含 HIGHLIGHT/ROWTINT 配置。

## 2. 实现

- [x] 2.1 `canonical_layers_key` 过滤纯渲染层（HIGHLIGHT/ROWTINT/JSON_FIELD_HIGHLIGHT/JSON_STRUCTURED/BOOKMARK/FOLDER），其余类型保守保留。
- [x] 2.2 测试校验缓存命中后新渲染配置仍通过 `CommitPlan` 生效（style_token 与 rowtint token）。

## 3. 验证

- [x] 3.1 宿主缓存/规范化键测试通过。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
