# Proposal

## Why

`LogViewer` 每次重渲染时，每个 `LogRow` 都要重新 `new Map(layers)`、过滤有效图层，并把 configs `JSON.stringify` 一次作为渲染缓存 key；搜索高亮还会为每一行重新编译同一个正则。行数越多，重复工作越明显，滚动/主题切换时尤其浪费。

## What Changes

- 新增 `frontend/src/rendering/layerPlan.ts`：
  - `buildLayerPlan(layers)` 一次计算有效图层 `types/configs` 与配置签名；
  - 空图层返回冻结的 `EMPTY_LAYER_PLAN`。
- `LogViewer` 用 `useMemo` 按 `layers` 构建计划，下传 `layerPlan`；`LogRow` 不再持有 `layers`、不再逐行建 Map/过滤/序列化。
- `renderLayers` 接受预计算签名，避免每行 `JSON.stringify`。
- `registry.buildMatcher` 增加有界正则缓存：同 query/配置复用同一 `RegExp`。
- 新增单测：计划只构建一次、禁用图层排除、签名复用、正则复用。

## Capabilities

### New Capabilities

- `log-viewer-layer-plan`: 图层计划构建、行组件消费与匹配正则复用契约。

### Modified Capabilities

（无）

## Impact

- `frontend/src/rendering/layerPlan.ts`（新增）
- `frontend/src/rendering/registry.ts`
- `frontend/src/components/LogViewer.tsx`
- `frontend/src/components/logViewer/LogRow.tsx`
- `frontend/src/rendering/layerPlan.test.ts`、`matcherCache.test.ts`、`LogViewer.layerPlan.test.tsx`（新增）
