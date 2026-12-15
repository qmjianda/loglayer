# Proposal

## Why

`RelativeTimeFilterLayer` 的 `exclude_older`（“排除更早的日志”）只在**无法解析时间戳**时生效；解析成功但早于 cutoff 的行无论如何都会被排除。用户关闭该选项后，历史行仍被隐藏，配置语义与 UI 标签不一致。

## What Changes

- `filter_line` 在 `exclude_older=False` 时不再排除早于 cutoff 的行（保留所有已解析时间戳行）；无法解析的行继续按该开关决定。
- `exclude_older=True` 行为不变：早于 cutoff 排除，无法解析行排除。
- 新增测试覆盖旧行/缺失时间戳在开关两种取值下的结果。

## Capabilities

### New Capabilities

- `relative-time-exclude-older`: 相对时间过滤“排除更早日志”开关的逐行语义。

### Modified Capabilities

（无）

## Impact

- 后端：`backend/loglayer/builtin/time_range.py`
- 测试：`tests/unit/test_relative_time_exclude_older.py`
