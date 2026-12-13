# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `tests/unit/test_pipeline.py` 新增 `test_run_sync_returns_visible_and_matches`。
- [x] 1.2 运行该测试确认失败（红，`run_sync` 不存在）。

## 2. 实现

- [x] 2.1 拆出 `_compute_search_matches`、`_build_prefilters`、`_combine_prefiltered`。
- [x] 2.2 拆出 `_build_cmd_chain`、`_consume_visible`、`_run_visibility_pipeline`。
- [x] 2.3 `run()` 只做编排；保留 early return/计时/取消/清理。
- [x] 2.4 新增 `run_sync()`；`_refresh_watched_file` 两处复用。
- [x] 2.5 运行 pipeline/watch 测试转绿（18 passed）。

## 3. 验证

- [x] 3.1 相关测试 18 passed
- [x] 3.2 `python3 -m pytest -q` 全绿（313 passed / 32.74s）
- [x] 3.3 `ruff check` 通过；`PipelineWorker.run` 已不再触发 C901（剩余 StatsWorker.run 独立）
- [x] 3.4 `npm run e2e` 58 passed（224.11s）

## 4. 收尾

- [x] 4.1 `openspec-cn validate pipeline-worker-decomposition --strict`
- [x] 4.2 归档变更
