# Proposal

## Why

`canonical_layers_key` 仍把全部图层纳入计划缓存键，包括纯渲染层（HIGHLIGHT/ROWTINT/JSON_FIELD_HIGHLIGHT/JSON_STRUCTURED/BOOKMARK/FOLDER）：

- 用户仅修改高亮词/颜色、行着色规则或增删渲染层时，可见性/搜索匹配计划并未变化，却因缓存键不同触发整文件计划重算（1.3GB 日志场景明显）；
- 违反 `search-and-pipeline-cache`「只修改过滤或显示规则时搜索匹配结果可复用，不重新扫描全文件」。

先红：新增宿主测试 `plan_cache_reuses_result_across_render_layer_changes`：第二次 `ApplyView` 仅修改 HIGHLIGHT 词/颜色并增加 ROWTINT，初始 `computed == 2`（期望保持 1、`memory_hit == 1`）；同时规范化键测试因渲染层配置进入 key 失败。

## What Changes

- `state.rs::canonical_layers_key` 仅纳入影响计划的图层；排除纯渲染显示层 `HIGHLIGHT`、`ROWTINT`、`JSON_FIELD_HIGHLIGHT`、`JSON_STRUCTURED`、`BOOKMARK`、`FOLDER`（未知/过滤/变换层继续保持保守纳入，`LEVEL` 同时影响可见性因此保留）。
- 缓存命中后 `CommitPlan` 仍用最新 `layers_json` 更新 `session.render_layers`，确保高亮/行背景配置立即生效。
- 测试验证：缓存命中且读取行返回新高亮 style_token 与行背景 token；LEVEL 配置变化仍使计划键不同。
- 不改变可见性/匹配计划语义与协议。

## Capabilities

### Modified Capabilities

- `search-and-pipeline-cache`：计划缓存标识排除纯渲染层，渲染规则变化复用计划结果并立即应用新渲染配置。

## Impact

- 本地宿主：`crates/loglayer-local/src/state.rs`、`crates/loglayer-local/src/host.rs`
- 协议/前端无变化、不改版本号。
