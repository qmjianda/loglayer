# Design

## Context

`FileBridge._on_indexing_finished` 在索引完成后先同步写内存热缓存，再起后台线程 `_write_cache(path, offsets, encoding, file_hash=..., file_size=...)` 落 SQLite。`_write_cache` 内使用 `self._cache`（执行时读取），而 `set_workspace_dir` 会关闭旧 cache 并替换 `self._cache`。因此延迟执行的后台线程可把 ws1 的索引写进 ws2 的 cache.db。

## Decisions

- `_on_indexing_finished` 捕获 `cache = self._cache`；若为 None 跳过；后台线程 kwargs 增加 `cache=cache`。
- `_write_cache(..., cache=None)`：
  - `target_cache = cache if cache is not None else self._cache`（兼容直接调用/测试）。
  - 若显式传入 cache 且 `target_cache is not self._cache`（工作区已切换），直接 return，不写新工作区。
  - 后续 `put`/`enforce_limit` 使用 `target_cache`。
- `SqliteMetadataCache.put` / `enforce_limit` 获取锁后若 `_conn is None` 直接返回；保证关闭竞态不抛错。
- 测试等待方式：轮询 `bridge._cache.get_entries()` 直到期望条目数或超时 5s，避免固定 sleep。

## Non-Goals

- 不改变缓存格式、LRU 策略与工作区缓存路径规则。
- 不尝试在切换工作区时等待所有后台写线程完成（保持非阻塞，允许丢弃未落盘缓存）。
