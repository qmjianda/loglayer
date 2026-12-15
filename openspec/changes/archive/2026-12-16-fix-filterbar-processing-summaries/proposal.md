# Proposal

## Why

过滤条对 RANGE 与 TRANSFORM 只显示图层名称，不显示实际范围/查找替换内容。多个同类图层同时启用时，用户无法从顶部判断哪条范围或替换正在生效，只能逐个打开检视面板确认。

## What Changes

- `FilterBar.layerLabel` 增加 RANGE 摘要（`start ~ end`）与 TRANSFORM 摘要（`find → replace`，替换为空时显示“空”）。
- 配置缺失时回退图层名称，保持现有布局与图标。
- 新增组件测试覆盖两种摘要与缺失配置回退。

## Capabilities

### New Capabilities

- `filterbar-processing-summaries`: 过滤条对范围/替换图层的可读摘要。

### Modified Capabilities

（无）

## Impact

- 前端：`frontend/src/components/FilterBar.tsx`、`frontend/src/components/FilterBar.test.tsx`
