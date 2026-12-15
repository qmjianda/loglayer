# Proposal

## Why

时间范围过滤层的内置 ISO 正则允许 `Z`/时区偏移后缀，但解析格式只尝试无时区的 `%Y-%m-%dT%H:%M:%S`：带 `Z`/偏移的边界解析失败后静默变成“无边界”，带时区的日志行解析失败后可能落入 `HH:MM:SS` 格式被当作 1900 年，从而被错误排除。Unix 时间戳正则优先捕获 10 位，13 位毫秒时间戳会丢失毫秒。前端配置校验也不接受后端已支持的时区后缀与逗号毫秒。

## What Changes

- 统一时间戳解析：为 `TimeRangeFilterLayer` / `RelativeTimeFilterLayer` 增加时区（`Z`、`±HH:MM`、`±HHMM`）、点/逗号毫秒与标准/ISO 混合候选格式；aware 时间统一归一化为 UTC naive 后比较。
- 边界解析失败不再静默忽略：支持同样的时区/毫秒格式；仍无法解析时保持“无边界”的安全回退。
- Unix 正则优先捕获 13 位毫秒时间戳并加数字边界。
- 前端 `layerValidation` 的时间边界校验接受 `Z`/偏移/逗号毫秒并严格校验日期字段；继续拒绝非法日期。
- 新增验收测试覆盖时区边界/日志行、毫秒、13 位 Unix、相对时间解析与前端校验；不改变相对时间的 now 锚点语义。

## Capabilities

### New Capabilities

- `time-filter-timezone`: 时间过滤的时区/毫秒/Unix 解析与前后端校验一致性。

### Modified Capabilities

（无）

## Impact

- 后端：`backend/loglayer/builtin/time_range.py`
- 前端：`frontend/src/utils/layerValidation.ts`、`frontend/src/utils/layerValidation.test.ts`
- 测试：`tests/unit/test_time_filter_timezone.py`
