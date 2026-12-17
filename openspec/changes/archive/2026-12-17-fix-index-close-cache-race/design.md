# Design

## Context

`_on_indexing_finished` 中 `fileLoaded.emit` 是同步信号广播（同时测试/回调可能触发关闭/切换）。当前顺序：

1. session.line_offsets = offsets
2. fileLoaded.emit
3. _snapshot_file_hash(session) → 依赖 session.mmap/file_obj
4. cache.cache_offsets_memory
5. 启动后台 _write_cache

若 2 期间 session 被 close，第 3 步拿到 None 并跳过 4/5，缓存永久丢失（直到重开再索引），测试表现为 ws1 无缓存条目。

## Decisions

- 在第 2 步前完成：`cache = self._cache`、`from_cache` 判断、`_snapshot_file_hash(session)`、`cache_offsets_memory(...)`。只有 `file_hash is not None and cache is not None` 才准备写回。
- 第 2 步后仅启动后台线程，参数全部使用已捕获值（path/offsets_snapshot/encoding/file_hash/session.size/cache），不再访问 session.mmap。
- 新增确定性测试：连接 `bridge.fileLoaded` 回调，在回调里调用 `bridge.close_file(file_id)`，随后轮询断言工作区 cache 有 1 条记录；旧实现因快照为 None 失败。

## Non-Goals

- 不改变缓存路径/LRU/工作区切换隔离逻辑（上一轮已完成 cache 实例捕获）。
- 不要求 close_file 必须写完缓存（关闭恰在索引 worker 未完成前仍允许无缓存），只保证已进入 `_on_indexing_finished` 后的快照可完成写回。
