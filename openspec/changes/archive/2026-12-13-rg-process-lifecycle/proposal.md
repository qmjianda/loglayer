# Proposal

## Why

后端有五处独立的 ripgrep 子进程管理：`compute_search_matches`、`PipelineWorker.run`、`StatsWorker._run_layer_stats`、`_scan_log_level_stats`、`search_workspace`。它们各自处理 spawn、stdout、stderr、超时、退出码与清理；退出码白名单不一致（管线允许 `-13/141`，搜索只允许 `0/1`），修一处容易漏四处，取消/异常路径存在孤儿进程风险。

## What Changes

- 新增 `backend/loglayer/bridge/rg_process.py`：
  - `RgProcess`：单进程上下文管理器，统一 spawn、bounded input、stderr、超时、退出码、取消与清理。
  - `RgProcessChain`：多段 rg 管线，负责串联 stdin/stdout、下游优先 wait、整链清理。
- 迁移五处调用：
  - `compute_search_matches`、`_scan_log_level_stats`、`search_workspace` 使用 `RgProcess`；
  - `PipelineWorker.run`、`StatsWorker._run_layer_stats` 使用 `RgProcessChain`。
- 调用方保留各自的流式解析循环；不引入逐行回调。
- 新增 `tests/unit/test_rg_process.py`，覆盖 0/1/2/-13/141、stderr、取消、超时、bounded input 与链式清理。

## Capabilities

### New Capabilities

- `rg-process-lifecycle`: 统一 ripgrep 子进程的启动、退出码、取消、超时与回收契约。

### Modified Capabilities

（无）

## Impact

- 新增 `backend/loglayer/bridge/rg_process.py`
- `backend/loglayer/bridge/search_matching.py`
- `backend/loglayer/bridge/workers.py`
- `backend/loglayer/bridge/file_bridge.py`
- 新增 `tests/unit/test_rg_process.py`
- 现有搜索/管线/统计/工作区搜索的响应结构不变
