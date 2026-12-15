# Proposal

## Why

行偏移索引缓存存在时序一致性缺陷：

- 索引完成后的后台 `_write_cache` 线程在**写入时**才计算文件哈希与大小，而不是索引快照时。如果文件在后台线程执行前被追加，旧偏移会被打上新文件的哈希写入 SQLite；下次打开文件时哈希校验通过，直接使用旧偏移，导致丢失新增行（实测 2 行文件重开后变为 1 行）。
- 内存偏移缓存只校验文件大小；同大小内容改写（如 `aaa\n` → `a\nb\n`）会命中旧偏移。
- SQLite `get` 仅在大小不一致时复算哈希，同大小内容改写同样命中旧偏移。

`test_watch_append_invalidates_reopen_cache` 的偶发失败即由第一条竞态触发。

## What Changes

- 索引完成时从**本次索引的 mmap/文件快照**计算哈希与大小，并随后台缓存写入传递；写缓存前校验当前文件仍与快照一致，不一致则跳过写入。
- 内存偏移缓存条目增加快照哈希，命中时同时校验大小与哈希。
- SQLite `get` 改为：大小不一致直接失效；大小一致时复算哈希并校验，检测同大小改写。
- 派生结果缓存（过滤/搜索）同样改为绑定管线开始时的文件快照哈希，避免管线结束写缓存时文件已变化导致陈旧可见行/匹配。
- 新增确定性回归测试：延迟后台写缓存 + 追加、内存同大小改写、SQLite 同大小改写、派生结果缓存快照哈希、正常缓存命中。

## Capabilities

### New Capabilities

- `index-cache-consistency`: 行偏移索引缓存（内存 + SQLite）与文件快照的一致性语义。

### Modified Capabilities

（无）

## Impact

- 后端：`backend/loglayer/bridge/file_bridge.py`、`backend/loglayer/metadata_cache.py`
- 测试：`tests/unit/test_cache_consistency.py`
