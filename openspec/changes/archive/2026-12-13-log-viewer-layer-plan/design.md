# Design

## Context

`LogRow` 当前在每次渲染中执行：

```ts
const byId = new Map(layers.map((l) => [l.id, l]));
const active = layers.filter((l) => isLayerEffectivelyEnabled(l, byId));
renderLayers(active.map(l => l.type), content, active.map(l => l.config));
```

`renderLayers` 内部 `JSON.stringify(configs)` 生成缓存 key；搜索高亮 `HIGHLIGHT` 每行 `new RegExp`。`LogRow` 是 memo 组件，但 `layers` 引用变化或行内容变化时这些工作都会重复。

## Decisions

1. **计划对象**
   - `LayerPlan = { types: string[]; configs: unknown[]; signature: string }`。
   - `buildLayerPlan` 用 `buildLayersById` + `isLayerEffectivelyEnabled` 过滤；`signature = JSON.stringify(configs)`，与现有渲染缓存 key 语义一致。
   - 空图层/全部禁用返回冻结的 `EMPTY_LAYER_PLAN`，保证引用稳定。

2. **LogViewer**
   - `const layerPlan = useMemo(() => buildLayerPlan(layers), [layers])`。
   - 下传 `layerPlan`，不再把 `layers` 传给每一行。

3. **LogRow**
   - props 改为 `layerPlan?: LayerPlan`；`layerResult` 只依赖 `layerPlan` 与 `content`。
   - 调用 `renderLayers(plan.types, content, plan.configs, plan.signature)`，跳过每行序列化。

4. **正则缓存**
   - `buildMatcher` 按 `source + regex/caseSensitive/wholeWord/global` 生成 key，命中复用同一 `RegExp`。
   - 有界 LRU（上限 256），避免任意 query 无限增长。
   - `matchAll` 内部会克隆正则，不修改共享实例的 `lastIndex`；`ROWTINT` 使用非 global 正则，`test` 不产生状态。

## Test Strategy

- `layerPlan.test.ts`：启用/禁用/文件夹级联过滤、空计划引用稳定、签名稳定。
- `matcherCache.test.ts`：同 query/配置返回同一实例；不同配置返回不同实例；`renderLayers` 使用预计算签名（不调用 `JSON.stringify`）。
- `LogViewer.layerPlan.test.tsx`：mock `buildLayerPlan`，渲染 100 行，断言一次渲染只构建一次计划。
- 现有 `registry.test.ts`、`renderCache.test.ts`、`LogViewer.*.test.tsx` 回归。

## Risks / Trade-offs

- 共享 `RegExp` 实例：仅内部 `matchAll`（克隆）与非 global `test` 使用；若未来有调用方直接 `exec` global 正则，需改为克隆。
- `LayerPlan` 不包含主题/字号，主题切换只改 colors，不重建计划。
