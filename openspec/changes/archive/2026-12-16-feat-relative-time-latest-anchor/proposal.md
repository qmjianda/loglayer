# Proposal

## Why

`RELATIVE_TIME_FILTER` 固定以当前系统时间为截止基准。分析历史归档日志时，“最近 N 小时”通常为空，用户无法按“日志中最后 N 小时”筛选。需要提供可选锚点，同时保持现有 `now` 行为兼容。

## What Changes

- 新增配置 `anchor`：`now`（当前时间，默认）与 `latest`（日志中的最新时间戳）。
- `latest` 复用时间戳预编译解析，在文件快照上求最大时间戳；支持缓存与尾部追加增量更新，无可解析时间戳时保持 no-op。
- 非法 `anchor` 保持 no-op，不静默回退；前端配置校验与过滤条摘要同步。
- `latest` 在 watch 纯尾部追加时需要全量重算，避免旧行窗口边界失效；`now` 仍走现有增量快速路径。

## Capabilities

### New Capabilities

- `relative-time-latest-anchor`: 相对时间过滤的当前时间/最新日志时间锚点语义与前端校验。

### Modified Capabilities

（无）

## Impact

- 后端：`backend/loglayer/builtin/time_range.py`、`backend/loglayer/bridge/workers.py`、`backend/loglayer/bridge/file_bridge.py`
- 前端：`frontend/src/utils/layerValidation.ts`、`frontend/src/components/FilterBar.tsx`
- 测试：后端锚点/管线/追加用例；前端校验与摘要用例
