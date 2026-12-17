# Proposal

## Why

排查 flaky 用例 `tests/unit/test_cache_workspace.py::test_workspace_cache_isolated` 发现真实缓存隔离缺陷：

- 索引完成后 `_on_indexing_finished` 启动后台线程调用 `_write_cache`，线程执行时才读取 `self._cache`。
- 若工作区在后台写回前已切换（`set_workspace_dir` 关闭旧 cache 并重建新 cache），旧工作区文件的索引会被写入**新工作区** cache，破坏工作区缓存隔离；若旧 cache 恰好已关闭还可能打印写缓存错误。
- 测试侧仅 `sleep(0.1)` 等待后台写回，CI 负载高时偶发条目未落盘失败（flaky）。

## What Changes

- 索引完成时捕获当前 `cache` 实例传给 `_write_cache`；`_write_cache` 仅在传入 cache 仍是当前 `self._cache` 时写入，否则静默丢弃（宁可 miss 不写错工作区）。
- `SqliteMetadataCache.put` / `enforce_limit` 在连接已关闭时安全 no-op，避免切换工作区过程中与后台写线程竞争报错。
- `test_cache_workspace_isolated` 改用确定性轮询等待后台缓存写回，移除 `sleep(0.1)`；新增「延迟后台写回遇工作区切换不污染新工作区缓存」回归用例。

## Capabilities

### Modified Capabilities

- `cache-lru-eviction` / `index-cache-consistency`：补充工作区切换与后台缓存写回并发约束。

## Impact

- 后端：`backend/loglayer/bridge/file_bridge.py`、`backend/loglayer/metadata_cache.py`。
- 测试：`tests/unit/test_cache_workspace.py`。
- 无前端/依赖/版本变更。
