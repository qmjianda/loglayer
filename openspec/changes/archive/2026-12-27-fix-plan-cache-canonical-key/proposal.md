# Proposal

## Why

`host::spawn_plan_job` 使用 `layers_json` 原文（RPC `LayerDto` 数组序列化）计算计划缓存键，导致功能等价视图频繁失效并重算整文件：

- `LayerDto` 包含大量与计划结果无关的 UI 元数据：图层 `id`、`name`、`isCollapsed`、`isLocked`、`isSystemManaged`、`groupId`；仅折叠/改名/锁定/换 id 后再次同步同一功能配置即缓存未命中；
- 配置对象嵌套键顺序不同也会产生不同哈希，即使 JSON 语义完全相同。

先红：新增宿主测试 `plan_cache_reuses_result_across_ui_metadata_changes`：第二次 `ApplyView` 仅改变 `id/name/isCollapsed/isLocked/groupId/isSystemManaged`，初始 `cacheStats.pipeline.computed == 2`（期望保持 1、`memory_hit == 1`）。

## What Changes

- `state.rs` 新增 `canonical_json`（对象键递归排序）与 `canonical_layers_key`（仅按顺序包含每层 `type/enabled/config`）；`plan_cache_key` 改为接收 `&[LayerSpec]` 并哈希规范化图层键。
- `host.rs::spawn_plan_job` 使用 `plan_cache_key(&source, &layers, &search_key)`；`layers_json` 仍用于会话渲染层与协议 DTO。
- 保持图层顺序敏感、`enabled`/配置变化失效以及源版本/编码/搜索键参与缓存键；不改变计划结果语义。
- 新增 `canonical_layers_key_ignores_ui_metadata_and_config_key_order` 单测（含嵌套配置键排序、enabled/query 变化不等）。

## Capabilities

### Modified Capabilities

- `search-and-pipeline-cache`：计划缓存标识只包含功能字段并规范化配置键序，忽略 UI 元数据。

## Impact

- 本地宿主：`crates/loglayer-local/src/state.rs`、`crates/loglayer-local/src/host.rs`
- 协议/前端无变化、不改版本号。
