# Proposal

## Why

用户打开多行格式化 JSON 文件后配置 JSON 过滤图层，配置完全正确却只得到“没有可见行”：图层名称未限定 JSON Lines，界面也不提示当前文件不是 JSON Lines。同时 JSON 过滤配置区固定 `h-56`（约 224px）且不可调整，四个字段加标签/提示文案必须内部滚动，输入不便。

## What Changes

- 不改多行 JSON 解析能力（明确非目标）；将 JSON 过滤/高亮图层的显示名称与描述限定为 JSON Lines。
- 选中 `JSON_FIELD` / `JSON_FIELD_HIGHLIGHT` 图层且当前文件 `jsonLines=false` 时，在配置区显示明确警告与转换示例，避免静默空结果。
- 配置/摘要区改为稳定且可拖拽调整的分割区域：默认高度更大、支持鼠标与键盘调整、双击复位，高度持久化并做脏数据校验；切换/选中图层不改变区域高度，避免鼠标漂移。
- JSON 字段过滤/高亮表单紧凑布局：`exists` 时隐藏匹配值输入，`operator` 与 `value` 同行。
- 同步更新 README、帮助页与相关测试。

## Capabilities

### New Capabilities

- `json-filter-ux`: JSON Lines 过滤图层的范围提示、非 JSON Lines 文件警告，以及稳定可调整的图层配置区布局。

### Modified Capabilities

<!-- 现有 structured-json-logs 的逐行过滤语义保持不变；本次仅改进文案、提示与配置区交互。 -->

## Impact

- 后端：仅更新 JSON 字段过滤/高亮图层的 `display_name` / `description`（行为不变）。
- 前端：`InspectorPanel` 配置区布局与高度持久化、`DynamicForm` JSON 字段紧凑布局、文案与帮助页/README。
- 存储：`utils/storage.ts` 新增登记 `inspectorConfigHeight` key，按持久化边界规范完成脏数据回退。
- 测试：前端 vitest、相关 pytest 契约测试与 e2e JSON 过滤警告场景。
- 非目标：不支持多行格式化 JSON 解析、JSONPath 或跨文件字段聚合。
