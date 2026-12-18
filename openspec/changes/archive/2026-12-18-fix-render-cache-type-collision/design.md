# Design

## Context

`renderLayers(types, content, configs, configSignature)` 以 `content + '\0' + (configSignature ?? JSON.stringify(configs))` 作为全局 LRU 缓存 key。`buildLayerPlan` 的签名只序列化 `configs`；不同图层类型可以拥有相同配置（例如默认 `{}`，或相同的 `{ query, color }`），且全局缓存跨面板/文件共享，因此类型未进入 key 会发生误命中。

## Decisions

- 在 `renderLayers` 内部构造 key：`types.join('\0') + '\0' + content + '\0' + signature`。类型序列先于内容且用与内部字段相同的分隔符隔离；图层类型为固定枚举字符串，不含 `\0`。
- 不改 `LayerPlan.signature` 格式，避免破坏现有计划测试与缓存签名语义；`renderLayers` 对所有调用方统一补齐类型维度（包括未传预计算签名的直接调用）。
- 不增加额外序列化开销：仅一次 `types.join`（类型数量通常极少），仍复用预计算签名，不逐行 `JSON.stringify(configs)`。

## Risks

- 低风险：缓存 key 变长但数量有界（LRU 500）；既有渲染器快照与缓存测试覆盖。新增回归测试验证类型隔离与原有组合渲染。
