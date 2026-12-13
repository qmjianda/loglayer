# Design

## Context

`run()` 当前是一个 200+ 行函数；`_refresh_watched_file` 在 fast append 与 full 两处重复：

```python
worker = PipelineWorker(...)
results = []; errors = []
worker.finished.connect(...); worker.error.connect(...)
worker.run()
if not results: raise OSError(...)
```

## Decisions

1. **按阶段抽方法，保持 `run()` 编排**
   - `_compute_search_matches`：复用预计算或 rg 搜索，填充 `search_ms`。
   - `_build_prefilters`：时间索引预过滤，填充 `prefilter_ms`；取消由调用方检查。
   - `_combine_prefiltered`：全预过滤时求交。
   - `_build_cmd_chain`：native 图层 rg 命令链，保持首段 target/后续 `-`。
   - `_consume_visible`：流式解析、逐行过滤、进度。
   - `_run_visibility_pipeline`：`RgProcessChain` + 消费 + finish。

2. **`run_sync()` 只做信号收集**
   - 连接 `finished/error`，调用 `run()`，无结果时抛 `OSError`。
   - `_refresh_watched_file` 两处改用，删除重复样板。
   - 异步路径 `_start_pipeline` 不变。

3. **不改变数据/性能契约**
   - 保留 `array('I')`、`line_base`、`prefiltered`、`progress.emit`、下游优先 wait。
   - `_processes` 仍指向 chain.processes，`_cleanup_processes` 兜底保留。

## Test Strategy

- 新增 `test_run_sync_returns_visible_and_matches`。
- 现有 `test_pipeline.py`、`test_bridge_core.py`、`test_file_watch_refresh.py` 回归。
- `ruff --select C901` 验证 `run` <15。
- e2e 58 例。

## Risks / Trade-offs

- **纯结构重构**：任何结果差异由现有 pipeline/watch 测试暴露。
- **run_sync 异常语义**：与旧 `_refresh_watched_file` 的 `OSError` 一致。
- **计时**：搜索/预过滤/过滤计时仍在原阶段填充。
