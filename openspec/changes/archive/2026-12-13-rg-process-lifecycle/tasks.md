# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `tests/unit/test_rg_process.py`：`RgProcess` 覆盖退出码 0/1/2、stderr 摘要、取消、超时后进程已退出。
- [x] 1.2 同文件：`RgProcessChain` 覆盖两段管道、`-13/141` 允许、失败 stderr、整链无存活进程。
- [x] 1.3 同文件：`BoundedInput` 作为 stdin 时输出正确、feeder 被 join。
- [x] 1.4 运行测试确认失败（红，模块缺失）。

## 2. 实现

- [x] 2.1 新增 `backend/loglayer/bridge/rg_process.py`：`RgProcess`、`RgProcessChain`、退出码集合。
- [x] 2.2 `compute_search_matches` 迁移到 `RgProcess`，保留取消/返回已收集匹配语义。
- [x] 2.3 `_scan_log_level_stats`、`search_workspace` 迁移到 `RgProcess`。
- [x] 2.4 `PipelineWorker.run` 迁移到 `RgProcessChain`，保留流式解析、`_processes` 兼容字段。
- [x] 2.5 `StatsWorker._run_layer_stats` 迁移到 `RgProcessChain`，保留 `check=False` 打印行为。
- [x] 2.6 运行验收测试转绿（10 passed）。

## 3. 验证

- [x] 3.1 相关测试 53 passed（rg_process/pipeline/stats/log_level/search）
- [x] 3.2 `python3 -m pytest -q` 全绿（302 passed / 30.10s）
- [x] 3.3 `ruff check backend tests` 通过
- [x] 3.4 `npm run e2e` 保持 58 passed / 5 deselected（219.87s）
- [x] 3.5 手动/基准：搜索与管线结果与迁移前一致，无孤儿进程（由 `test_rg_process.py` 与现有搜索/管线测试覆盖）

## 4. 收尾

- [x] 4.1 `openspec-cn validate rg-process-lifecycle --strict`
- [x] 4.2 归档变更
