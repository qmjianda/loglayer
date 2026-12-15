# Proposal

## Why

自定义时间范围图层（`TIME_RANGE`）要求用户在时间正则里提供一个捕获组。若用户填写了无捕获组的正则（如 `\d{4}-\d{2}-\d{2}`），一旦行匹配：

- 逐行过滤路径 `match.group(1)` 抛 `IndexError: no such group`，管线线程报错，整个文件处理失败；
- 时间索引预过滤路径 `_read_key` 捕获异常后把每行都当作“无时间戳”，预过滤结果为空，图层静默隐藏所有行。

两种路径行为不一致，且都没有可用提示。

## What Changes

- 时间戳提取统一为：有捕获组取 group(1)，无捕获组取整个匹配 group(0)。
- 同步修改 `TimeLayer.filter_line`、`TimeRangeIndex._read_key` 与 `TimeRangeIndex.query`，保证预过滤与逐行结果一致。
- 图层字段提示更新为“需包含一个捕获组；无捕获组时使用整个匹配”。
- 新增单测：无捕获组直接过滤不崩溃且结果正确；无捕获组经 PipelineWorker/时间索引仍得到相同可见行；有捕获组行为不变。

## Capabilities

### New Capabilities

- `time-layer-pattern-safety`: 自定义时间正则有无捕获组时的统一提取与安全回退。

### Modified Capabilities

（无）

## Impact

- 后端：`backend/loglayer/builtin/time.py`、`backend/loglayer/time_index.py`
- 测试：`tests/unit/test_time_layer_pattern.py`
