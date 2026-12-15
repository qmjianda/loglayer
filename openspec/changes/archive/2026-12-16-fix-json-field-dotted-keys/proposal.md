# Proposal

## Why

JSON Lines 字段采样会把键名原样拼进点路径。Kubernetes/OTel 等日志常使用 `k8s.pod`、`a.b` 这类本身含点号的键；当前 `resolve_field` 无条件按点拆分，导致：

- 采样面板显示 `k8s.pod` 字段与候选值，但过滤/高亮按嵌套路径查找失败；
- 嵌套对象中的字面键（如 `{"nested":{"a.b":2}}`）同样无法访问；
- 同一路径既可能是嵌套结构也可能是字面键时，没有稳定语义。

前端 JSON 字段高亮使用独立解析器，存在相同问题。

## What Changes

- 后端 `resolve_field` 改为分层匹配：优先把“剩余路径的最长字面前缀”当作当前对象的键；无字面键时再按下一点段进入嵌套对象。数组下标逻辑保持不变。
- 采样时跳过空键，避免生成空字段路径。
- 前端 `jsonHighlightRenderer.resolveField` 采用相同算法，保证过滤与高亮的路径语义一致。
- 新增后端单测（采样/过滤/解析）与前端渲染器单测；更新文档说明字面点号键。

## Capabilities

### New Capabilities

- `json-field-path-resolution`: JSON 字段路径对字面点号键、嵌套对象与数组下标的统一解析语义。

### Modified Capabilities

（无）

## Impact

- 后端：`backend/loglayer/json_logs.py`
- 前端：`frontend/src/rendering/jsonHighlightRenderer.ts`
- 测试：`tests/unit/test_json_field_paths.py`、`frontend/src/rendering/jsonFieldHighlightRenderer.test.ts`
- 文档：`README.md`
