# Spec Delta

## ADDED Requirements

### Requirement: 管线 CacheStore 访问与并发工作区切换串行化

`FileBridge` 获取 `CacheStore` 以及通过其查询/写回过滤与搜索缓存 MUST 在 `_workspace_lock` 内执行。`_start_pipeline` 的缓存 lookup、`_commit_pipeline_result` 的缓存写回、`get_diagnostics` 的缓存统计读取、`get_cache_config`/`set_cache_size_mb`/`clear_cache` 的缓存对象访问与并发 `set_workspace_dir` MUST 串行，不得因旧 SQLite 缓存连接被关闭而抛 `NoneType`/已关闭连接异常。

#### Scenario: 管线查询过滤缓存期间切换工作区

- **WHEN** 线程 A 正在 `_start_pipeline` 的 `cache_store.get_pipeline` 查询，线程 B 同时调用 `set_workspace_dir(ws2)`
- **THEN** 线程 B 等待缓存查询完成后才关闭旧 SQLite 缓存并切换到 ws2
- **AND** 线程 A 不抛 `NoneType`/已关闭连接异常，管线按 lookup 结果继续
- **AND** 切换完成后 `_workspace_dir` 指向 ws2

#### Scenario: 管线写回与配置清理并发切换

- **WHEN** 管线写回过滤/搜索缓存，或 `/api/cache_config`/`/api/cache/clear` 访问缓存时发生工作区切换
- **THEN** 操作使用同一工作区缓存实例完成或在锁内安全创建新实例，不抛已关闭数据库异常
