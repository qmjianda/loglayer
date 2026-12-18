# Spec Delta

## ADDED Requirements

### Requirement: 渲染缓存 key 区分图层类型

`renderLayers` 的全局渲染结果缓存 key SHALL 同时包含渲染器类型序列、行内容与配置签名；在收到预计算计划签名时 MUST 继续复用该签名而不得重复序列化 configs。相同内容、相同配置/签名但不同类型（或不同类型顺序）的调用 MUST NOT 互相命中缓存结果。

#### Scenario: 不同类型同配置不串用缓存

- **WHEN** 先以 `ROWTINT` 与配置 `{ query: 'ERROR', color: '#00ff00' }` 渲染某行，再以相同内容、相同配置与相同计划签名但类型 `HIGHLIGHT` 调用 `renderLayers`
- **THEN** 第二次调用返回 `HIGHLIGHT` 产出的 segments 且 `rowStyle` 为空
- **AND** 不返回第一次 `ROWTINT` 缓存的空 segments/整行背景
