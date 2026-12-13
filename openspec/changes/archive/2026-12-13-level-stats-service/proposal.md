# Proposal

## Why

`FileBridge` 同时拥有文件会话、索引、管线调度与文件级统计缓存，统计相关状态/方法约 270 行，被 diagnostics、watch 追加、缓存清理交叉调用，类持续膨胀。`StatsWorker` 又用 `layer.__class__.__name__` 识别 Filter/Level 图层，插件或子类改名后统计静默缺失。

## What Changes

- 新增 `backend/loglayer/bridge/level_stats.py`：
  - `LevelStatsService` 拥有统计缓存、LRU、latest、inflight、generation、锁与 hit/miss 计数；
  - 接口 `get / append / invalidate / clear / snapshot`；
  - `scan_log_level_stats(rg_path, file_path)` 承载原 rg 流式扫描。
- `FileBridge` 只保留薄委托（`_calculate_log_level_stats`、`invalidate_stats`、`update_log_level_stats_append`、`_clear_stats_cache`）与诊断/测试兼容属性。
- 图层新增能力方法 `stats_query()`：返回自身统计条件或 `None`；`LevelLayer` 覆盖为等级正则。
- `StatsWorker` 改为按能力收集任务：过滤类图层（`category == FILTERING`）且有 `stats_query()` 时作为父过滤条件；不再出现 `__class__.__name__`。
- 旧式图层对象（无 `stats_query`）保留按 `query`/`levels` 属性的兼容路径，现有测试替身与第三方插件不失效。

## Capabilities

### New Capabilities

- `level-stats-service`: 文件级级别统计的缓存/并发/追加/失效契约，以及图层统计能力（`stats_query`）契约。

### Modified Capabilities

（无）

## Impact

- `backend/loglayer/bridge/level_stats.py`（新增）
- `backend/loglayer/bridge/file_bridge.py`
- `backend/loglayer/bridge/workers.py`
- `backend/loglayer/core.py` / `backend/loglayer/builtin/level.py`
- `tests/unit/test_level_stats_service.py`（新增）
- 现有 `tests/unit/test_log_level_stats.py` 14 例与 `test_stats_incremental_watch.py` 不改
