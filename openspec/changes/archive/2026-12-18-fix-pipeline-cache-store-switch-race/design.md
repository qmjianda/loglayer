# Design

## Context

`set_workspace_dir` 在 `_workspace_lock` 内关闭旧 `SqliteMetadataCache` 并重置 `_cache_store=None`。`CacheStore` 持有旧 `SqliteMetadataCache` 引用；若在锁外取得并调用其 `get_pipeline/get_search/put_*`，并发切换后旧 SQLite 连接已关闭（`_conn=None`），访问 `.execute` 即抛 `AttributeError`。

## Decisions

- `_get_cache_store` 在 `_workspace_lock` 内惰性创建 `CacheStore`，防止并发首次访问创建多实例。
- `_start_pipeline`：锁内完成 `_get_cache_store` + `compute_*_hash` + `get_pipeline/get_search`，返回后释放锁再启动 worker/命中处理；保持既有 `session.read_lock -> _workspace_lock` 锁顺序，`set_workspace_dir` 不获取会话锁，无死锁环路。
- `_commit_pipeline_result`：锁内完成 `put_pipeline/put_search`，随后释放再 `_apply_search_filter` 与信号发送。
- `get_diagnostics` 只在锁内读取 `cache_store.get_stats()`（纯内存统计），随后释放再遍历会话锁；`get_cache_config`/`set_cache_size_mb`/`clear_cache` 锁内完成 `_ensure_cache` 与缓存对象访问。
- 管线缓存读写仍很轻量（内存 LRU + 单行 SQLite），不持有锁覆盖 worker 计算。

## Risks

- 低风险：新增锁范围局限于毫秒级缓存操作；既有管线缓存、工作区切换、打开文件并发测试均覆盖，新增确定性并发测试验证修复。
