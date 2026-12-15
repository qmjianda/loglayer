# Proposal

## Why

`.loglayer/workspace.db` 或 `cache.db` 因崩溃、磁盘满、外部损坏变成非 SQLite 文件时，`sqlite3.connect` 后的 `PRAGMA`/建表会抛出 `DatabaseError`。当前 `WorkspaceStore` / `SqliteMetadataCache` 不处理该异常，`FileBridge.open_file` 外层捕获后返回 `False`，表现为：该工作区下任何日志都无法打开，且没有可操作的提示。

## What Changes

- 新增 SQLite 损坏隔离工具：把损坏主库及 `-wal`/`-shm` 移到 `<db>.corrupt-<timestamp>`，保留现场供人工恢复。
- `WorkspaceStore` 初始化采用“打开→失败→隔离→重建一次”的恢复流程；`SqliteMetadataCache` 同样处理。
- 恢复后正常建表并继续使用；有效数据库不受影响。
- 新增单测覆盖 workspace.db 损坏、cache.db 损坏、两者同时损坏时 FileBridge 仍能打开文件，以及有效库不误隔离。

## Capabilities

### New Capabilities

- `storage-corruption-recovery`: 工作区/缓存 SQLite 文件损坏时的隔离与自动重建。

### Modified Capabilities

（无）

## Impact

- 后端：`backend/loglayer/sqlite_resilience.py`（新增）、`backend/loglayer/workspace_store.py`、`backend/loglayer/metadata_cache.py`
- 测试：`tests/unit/test_sqlite_corruption_recovery.py`
