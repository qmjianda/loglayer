# Proposal

## Why

顶部过滤条（FilterBar）用于展示当前生效的过滤条件并支持一键选中/移除，但 `isFilteringLayer` 白名单只包含 FILTER/LEVEL/RANGE/TIME_RANGE/TRANSFORM。0.2.0 新增的 JSON 字段过滤以及 TIME_RANGE_FILTER、RELATIVE_TIME_FILTER 会真实过滤日志，却不在过滤条显示：仅启用 JSON 字段过滤时仍显示“无过滤条件”，用户也无法从过滤条移除。

## What Changes

- `LayerType` 枚举补齐 `ROWTINT`、`TIME_RANGE_FILTER`、`RELATIVE_TIME_FILTER`、`BOOKMARK`。
- `isFilteringLayer` 白名单补齐 `JSON_FIELD`、`TIME_RANGE_FILTER`、`RELATIVE_TIME_FILTER`（渲染层/系统层仍排除）。
- `FilterBar` 为新增过滤层提供图标与可读摘要（JSON 字段/运算符/值，时间范围起止，相对时间最近 N 单位）。
- 补充 `levelFilter.test.ts` 与 `FilterBar.test.tsx` 验收测试。

## Capabilities

### New Capabilities

- `filter-bar-layer-coverage`: 顶部过滤条覆盖所有生效的数据过滤图层，并提供可读摘要与移除入口。

### Modified Capabilities

（无）

## Impact

- 前端：`frontend/src/types.ts`、`frontend/src/utils/levelFilter.ts`、`frontend/src/components/FilterBar.tsx` 及对应测试
- 不影响后端过滤结果与持久化格式
