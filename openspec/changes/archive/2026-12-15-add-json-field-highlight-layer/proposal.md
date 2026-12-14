# Proposal

## Why

JSON Lines 日志排障时，用户常想突出慢请求、错误状态等异常行但保留上下文。现有 JSON_FIELD 只能过滤（会丢失上下文），HIGHLIGHT/ROWTINT 只能对原始文本做正则匹配，无法对嵌套字段做数值比较或类型感知匹配。为提升结构化日志分析效率，新增字段条件驱动的行高亮图层。

## What Changes

- 新增 builtin 渲染层 `JSON_FIELD_HIGHLIGHT`：配置字段路径、运算符（等于/包含/正则/存在/大于/小于）、匹配值、忽略大小写、颜色与不透明度；后端注册元数据，前端计算行样式。
- 前端新增 `jsonHighlightRenderer`：语义与 JSON_FIELD 对齐（点路径/数组下标、数值比较、类型不符不匹配、非法配置 no-op），仅作用于可见行，复用渲染缓存与错误隔离。
- 抽取共享颜色工具供 ROWTINT 与 JSON 高亮复用（hex + opacity → rgba）。
- 更新类型枚举、图层简称、README/HelpPanel，并补充后端与前端验收测试。

## Capabilities

### New Capabilities

- `json-field-highlight`: 按 JSON 字段条件对可见日志行着色（数值阈值、嵌套字段、数组下标）。

### Modified Capabilities

（无）

## Impact

- 后端：`backend/loglayer/builtin/json_field_highlight.py`（新增）、`backend/loglayer/registry.py`
- 前端：`frontend/src/rendering/jsonHighlightRenderer.ts`（新增）、`frontend/src/rendering/color.ts`（新增）、`frontend/src/rendering/registry.ts`、`frontend/src/types.ts`、`frontend/src/hooks/useLayerManagement.ts`
- 文档：`README.md`、`frontend/src/components/HelpPanel.tsx`
- 测试：`tests/unit/test_json_field_highlight.py`、`frontend/src/rendering/jsonFieldHighlightRenderer.test.ts`
