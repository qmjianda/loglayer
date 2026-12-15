# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `tests/unit/test_cache_consistency.py`：
  - 延迟后台 `_write_cache` 到文件追加之后执行，重开必须重新索引并看到 2 行。
  - 内存缓存同大小改写（`aaa\n` → `a\nb\n`）后重开必须得到 2 行。
  - SQLite 缓存同大小改写后 `get` / `get_offsets` 必须失效。
  - 未变更文件仍可命中缓存（`from_cache=True`）。
  - 过滤/搜索缓存用旧快照 hash 写入后必须未命中。
- [x] 1.2 运行目标测试确认失败（红）。

## 2. 实现

- [x] 2.1 新增 mmap/句柄快照哈希工具；索引完成时计算快照 hash/size 并传给内存缓存与 `_write_cache`。
- [x] 2.2 `_write_cache` 使用快照 hash/size，写前校验文件未变化，变化则跳过。
- [x] 2.3 内存缓存条目增加 hash 校验；SQLite `get` 大小不一致直接失效、大小一致复算 hash。
- [x] 2.4 `CacheStore.put_pipeline/put_search` 支持快照 hash；管线写入绑定 `session.pipeline_file_hash`。
- [x] 2.5 修复 `test_watch_append_invalidates_reopen_cache` 的偶发失败根因（不改测试等待逻辑）。

## 3. 验证与收尾

- [x] 3.1 目标测试先红后绿；全量 `python3 -m pytest -q` 连续两次通过
- [x] 3.2 `ruff check backend tests tools`
- [x] 3.3 `openspec-cn validate fix-index-cache-race --strict` 并归档，主规范纳入同一 PR
