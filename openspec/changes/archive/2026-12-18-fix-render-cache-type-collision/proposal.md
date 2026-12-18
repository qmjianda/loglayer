# Proposal

## Why

`renderLayers` 的跨行渲染结果缓存 key 只包含“行内容 + 配置签名”，未包含渲染器类型。不同图层类型（如 `ROWTINT` 与 `HIGHLIGHT`）可能拥有相同配置对象与相同的预计算计划签名，导致先渲染的图层结果污染后渲染的图层：后者的 `segments`/`rowStyle` 直接从缓存取到错误结果（表现为高亮消失、整行着色误用）。该缓存为全局 LRU，跨行、跨面板/文件共享，问题会影响所有使用相同内容的日志行。

已通过先红测试复现：`renderLayers(['ROWTINT'], content, [config], signature)` 后再调用 `renderLayers(['HIGHLIGHT'], content, [config], signature)` 返回空 segments。

## What Changes

- `renderLayers` 缓存 key 增加渲染器类型序列（`types`），保留“收到预计算签名时不重复 `JSON.stringify(configs)`”的既有语义。
- 新增回归测试覆盖“同内容、同配置、同计划签名、不同图层类型”不串用缓存。

## Capabilities

### Modified Capabilities

- `render-throttling`：渲染结果跨行缓存 key 必须同时区分图层类型与配置签名。

## Impact

- 前端：`frontend/src/rendering/registry.ts`、`frontend/src/rendering/registry.test.ts`。
