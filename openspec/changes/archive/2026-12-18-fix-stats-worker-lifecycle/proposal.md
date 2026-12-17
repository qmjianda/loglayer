# Proposal

## Why

`sync_decorations` 重建渲染层统计时直接覆盖 `session.workers["stats"]`，未退役旧的 `StatsWorker`：

- 连续调整高亮图层等装饰配置会遗留未取消的旧 worker，其线程/ripgrep 进程持续运行并可能在新统计之后 emit 过期 `statsFinished` 覆盖新统计；
- 多次同步会累积线程与子进程，属于资源泄漏，违反性能与资源红线。

## What Changes

- `sync_decorations` 在提交新渲染层后先弹出并 `_retire_worker` 旧 stats worker，再按需启动新 worker；无查询渲染层时旧 worker 同样被退役。
- `_start_pipeline` 退役 pipeline/stats worker 时改为 `pop`，避免 `session.workers` 保留已退役引用。
- 新增 `tests/unit/test_stats_worker_lifecycle.py` 覆盖单次与连续同步退役行为。

## Capabilities

### Modified Capabilities

- `stats-worker-lifecycle`（新增）：装饰层同步时统计 worker 退役与无泄漏契约。

## Impact

- 后端：`backend/loglayer/bridge/file_bridge.py`、新增 `tests/unit/test_stats_worker_lifecycle.py`。
