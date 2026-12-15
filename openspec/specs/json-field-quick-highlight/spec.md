# json-field-quick-highlight Specification

## Purpose

约定 JSON 字段 chip 的一键高亮入口：保留点击字段过滤语义，同时可直接生成预填字段的 JSON 字段高亮图层，降低多步配置成本。

## Requirements

### Requirement: JSON 字段 chip 支持一键高亮

`InspectorJsonFields` SHALL 在传入 `onHighlightField` 时为每个字段渲染独立的高亮按钮（带可访问名称与 title），点击回调字段路径且不得触发过滤回调；未传入回调时 MUST NOT 渲染高亮按钮。原字段按钮点击 MUST 继续触发过滤回调。

#### Scenario: 点击高亮按钮

- **WHEN** 点击字段 `user.name` 的高亮按钮
- **THEN** `onHighlightField` MUST 以 `user.name` 被调用
- **AND** `onSelectField` MUST NOT 被调用

#### Scenario: 兼容未传入回调

- **WHEN** 仅传入 `fieldPaths` 与 `onSelectField`
- **THEN** MUST 只渲染过滤按钮，不渲染高亮按钮

### Requirement: 面板生成预填 JSON 字段高亮图层

`InspectorPanel` SHALL 将字段高亮回调接线为新增 `JSON_FIELD_HIGHLIGHT` 图层，初始配置 `{field: path, operator: 'exists'}`；原有过滤入口 MUST 继续生成 `JSON_FIELD` 图层 `{field: path, operator: 'exists'}`。

#### Scenario: 点击字段高亮

- **WHEN** 在 JSON Lines 文件的右侧面板点击字段 `user.name` 的高亮按钮
- **THEN** `onAddLayer` MUST 以 `LayerType.JSON_FIELD_HIGHLIGHT` 与 `{field: "user.name", operator: "exists"}` 被调用
