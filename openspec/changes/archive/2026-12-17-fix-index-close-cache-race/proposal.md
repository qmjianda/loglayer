# Proposal

## Why

排查 `test_workspace_cache_isolated` 再次偶发失败发现：

- `_on_indexing_finished` 先更新 `session.line_offsets` 并同步 `fileLoaded.emit`，之后才调用 `_snapshot_file_hash(session)` 并通过 `session.mmap/file_obj` 计算哈希。
- `fileLoaded` 回调/并发 `close_file` 会执行 `session.close()`，将 `session.mmap`/`file_obj` 置 None 并标记 closed；随后 `_snapshot_file_hash` 返回 None，缓存写回被静默跳过（测试即偶发 5s 等不到缓存条目）。
- 顺序上还在 emit 之后访问 session 字段，存在 use-after-close 风险。

## What Changes

- 在 `_on_indexing_finished` 中把「捕获 cache 实例 + 计算文件快照 hash + 写入内存热缓存」提前到 `fileLoaded.emit` 之前完成；emit 后仅调度后台 SQLite 写回（使用已捕获的 hash/size/cache）。
- 补确定性回归测试：在 `fileLoaded` 回调中同步 `close_file`，仍应完成缓存写入且不报错。

## Capabilities

### Modified Capabilities

- `index-cache-consistency`：补充索引完成与关闭并发时的快照捕获顺序契约。

## Impact

- 后端：`backend/loglayer/bridge/file_bridge.py`。
- 测试：`tests/unit/test_cache_workspace.py`。
