# Proposal

## Why

右侧面板的 JSON 字段 chip 仅能生成过滤图层，会隐藏其他行；想“突出显示某字段所在行但保留上下文”只能从添加菜单手动新增 JSON 字段高亮图层并重新输入已展示的字段路径，操作繁琐且新能力不易发现。

## What Changes

- `InspectorJsonFields` 每个字段 pill 增加相邻高亮按钮（保持原字段按钮点击过滤行为与 aria-label），通过可选回调 `onHighlightField(path)` 通知上层；未传回调时不渲染高亮按钮。
- `InspectorPanel` 传入回调生成预填 `JSON_FIELD_HIGHLIGHT` 图层 `{field: path, operator: 'exists'}`，颜色/透明度使用 schema 默认值。
- 补充组件与 InspectorPanel 测试（过滤/高亮互不干扰、回调参数、可选 prop 兼容）。

## Capabilities

### New Capabilities

- `json-field-quick-highlight`: 从 JSON 字段 chip 一键创建预填字段的 JSON 字段高亮图层。

### Modified Capabilities

（无）

## Impact

- 前端：`frontend/src/components/InspectorJsonFields.tsx`、`frontend/src/components/InspectorPanel.tsx` 及对应测试
- 无后端/持久化/依赖变更
