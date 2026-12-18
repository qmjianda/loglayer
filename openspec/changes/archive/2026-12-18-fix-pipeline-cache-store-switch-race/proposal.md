# Proposal

## Why

第 44/45 轮分别将 `open_file` 的缓存查询与工作区统一存储串行化到 `_workspace_lock`，但管线过滤/搜索缓存层（`CacheStore`）仍在锁外使用：

- `_start_pipeline` 调用 `_get_cache_store()` 后在锁外执行 `get_pipeline/get_search`，并发 `set_workspace_dir` 关闭旧 SQLite cache 后，旧 `CacheStore._sqlite` 的 `_conn=None`，抛 `'NoneType' object has no attribute 'execute'`（确定性并发测试已复现），导致 `sync_layers` 失败或管线不启动；
- `_commit_pipeline_result` 写回 `put_pipeline/put_search`、`get_diagnostics` 取统计、`get_cache_config`、`set_cache_size_mb`、`clear_cache` 的 `_get_cache_store`/`_cache` 访问也存在同类竞态。

## What Changes

- `_get_cache_store` 纳入 `_workspace_lock`；`_start_pipeline` 的缓存哈希计算与 lookup、`_commit_pipeline_result` 的缓存写回、`get_diagnostics` 统计读取、`get_cache_config`、`set_cache_size_mb`、`clear_cache` 全部在 `_workspace_lock` 内完成对应缓存访问。
- 新增确定性并发回归测试：`_start_pipeline` 查询过滤缓存期间另一线程 `set_workspace_dir`，修复前抛 `NoneType.execute`，修复后正常完成且切换成功。

## Capabilities

### Modified Capabilities

- `index-cache-consistency`：补充管线 CacheStore 与并发工作区切换的串行化契约。

## Impact

- 后端：`backend/loglayer/bridge/file_bridge.py`、`tests/integration/test_pipeline_cache_switch_race.py`。
