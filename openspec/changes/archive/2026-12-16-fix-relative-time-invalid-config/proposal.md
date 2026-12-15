# Proposal

## Why

`RelativeTimeFilterLayer` 在 `value` 非正/非数字或 `unit` 非法时，异常分支固定回退为“最近 1 小时”并继续过滤。前端校验虽然提示配置错误（非阻塞），用户仍可能看到历史日志被意外隐藏，且与“配置无效”的预期不符。

## What Changes

- 初始化时严格校验 `value`（有限正数）与 `unit`（minutes/hours/days）；非法时 `cutoff_time=None`、`_active=False`，过滤为 no-op。
- `reset()` 重新计算时保持同一安全语义；合法配置行为不变。
- 新增测试：非法 unit/value（0、负数、NaN、Inf、非数字）不隐藏任何行；合法配置仍按 cutoff 过滤。

## Capabilities

### New Capabilities

- `relative-time-config-safety`: 相对时间过滤非法配置的安全 no-op 语义。

### Modified Capabilities

（无）

## Impact

- 后端：`backend/loglayer/builtin/time_range.py`
- 测试：`tests/unit/test_relative_time_invalid_config.py`
