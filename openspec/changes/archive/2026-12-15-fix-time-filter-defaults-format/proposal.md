# Proposal

## Why

时间过滤图层存在明显误用风险：`TIME_RANGE`（自定义）默认限制在 2026-01-01 单日、`TIME_RANGE_FILTER`（自动识别）默认限制在 2024 全年，用户从添加菜单新建后立即看到空日志；同时 `TIME_RANGE_FILTER` 的 `time_format` 下拉配置后端从未读取，选择 ISO/标准/Unix 均仍按全部格式解析。两个图层名称相近，缺少区分。

## What Changes

- 两个时间过滤图层起止默认值改为空（留空不限），无边界时为 no-op，填写任一边界后生效。
- `TimeRangeFilterLayer` 按 `time_format` 限定解析格式：auto 全格式、iso 仅 ISO 8601、standard 空格日期时间（含毫秒/逗号毫秒）、unix 仅 10 位秒时间戳；未知值回退 auto。
- `TimeLayer` 显示名改为“自定义时间范围”，前端简称补齐，FilterBar 自定义时间层显示起止摘要且无边界不展示正则。
- 新增后端默认值/格式选择测试与前端摘要测试，更新 README/HelpPanel。

## Capabilities

### New Capabilities

- `time-filter-layer-config`: 时间过滤图层的默认边界语义、格式选择与自定义时间图层展示。

### Modified Capabilities

（无）

## Impact

- 后端：`backend/loglayer/builtin/time.py`、`backend/loglayer/builtin/time_range.py`
- 前端：`frontend/src/components/FilterBar.tsx`、`frontend/src/hooks/useLayerManagement.ts` 及对应测试
- 测试：`tests/unit/test_time_filter_layer_config.py`（新增）、`frontend/src/components/FilterBar.test.tsx`
- 文档：`README.md`、`frontend/src/components/HelpPanel.tsx`
