# Proposal

## Why

live-tail 追加后 `FileBridge` 无条件 `time_index_cache.clear()`，下次时间过滤会为 1.3GB 文件全量重建索引（约 28s），尽管追加只影响末尾少量行。`TimeRangeIndex` 固定 `total_lines` 且只有全量 `build`，没有复用前缀的入口。

## What Changes

- `TimeRangeIndex` 记录 `last_key`，新增 `extend(reader, pattern, matcher, ...)`：
  - 只扫描 `[old_total, new_total)` 新增行；
  - 继续填充最后一个未满块，必要时追加新块；
  - 取消/失败时事务式回滚，不修改原索引；
  - 更新 `total_lines/sorted/last_key`。
- `TimeLayer.build_prefilter`：缓存索引行数落后于 reader 时先 `extend`，失败再全量重建。
- `FileBridge._refresh_watched_file`：append 且未触及最后一行时保留时间索引；replace/rewrite/truncate/touched_last_line 仍清空。
- 更新 `test_time_filter_refresh_appends_only_in_range`：追加后缓存保留，并在下一次全量分析后扩展。

## Capabilities

### New Capabilities

- `time-index-append-reuse`: 时间索引 append-only 扩展的读取范围、结果一致性与失效契约。

### Modified Capabilities

（无）

## Impact

- `backend/loglayer/time_index.py`
- `backend/loglayer/builtin/time.py`
- `backend/loglayer/bridge/file_bridge.py`
- `tests/unit/test_time_index_extend.py`（新增）
- `tests/integration/test_file_watch_refresh.py`
