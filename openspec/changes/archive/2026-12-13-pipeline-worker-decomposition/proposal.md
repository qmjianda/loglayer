# Proposal

## Why

`PipelineWorker.run` 复杂度 C901=52，混合搜索、预过滤、进程链、逐行过滤、失败回收与清理；`_refresh_watched_file` 又重复了“同步跑 worker/收集结果”的样板。管线语义改动需要同步多处，增量路径容易漂移。

## What Changes

- `run()` 只做编排；拆出：
  - `_compute_search_matches`、`_build_prefilters`、`_combine_prefiltered`；
  - `_build_cmd_chain`、`_consume_visible`、`_run_visibility_pipeline`。
- 新增 `run_sync()`：同步执行并返回 `(visible, matches)`，失败抛 `OSError`；`_refresh_watched_file` 两处复用。
- 保留 `array('I')`、`line_base`、流式消费、`RgProcessChain` 下游优先 wait、取消清理。
- 新增 `run_sync` 单测；现有 pipeline/watch 测试作为回归。

## Capabilities

### New Capabilities

- `pipeline-worker-orchestration`: PipelineWorker 的编排/预过滤/命令链/消费/同步执行契约。

### Modified Capabilities

（无）

## Impact

- `backend/loglayer/bridge/workers.py`
- `backend/loglayer/bridge/file_bridge.py`（`_refresh_watched_file` 复用 `run_sync`）
- `tests/unit/test_pipeline.py`
