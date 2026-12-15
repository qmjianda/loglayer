# Proposal

## Why

上一轮损坏恢复把所有 `sqlite3.DatabaseError` 都当作“文件损坏”：`OperationalError("database is locked")`、权限不足、只读文件等也会触发隔离重命名。若用户同时运行两个实例或文件被短暂锁定，正常数据库会被移走并重建，造成工作区数据丢失。

## What Changes

- 新增 `is_corruption_error`：仅识别明确的损坏消息（file is not a database、database disk image is malformed、malformed database schema、file is encrypted or is not a database）。
- `WorkspaceStore` / `SqliteMetadataCache` 仅在损坏错误时隔离重建；其它 `DatabaseError` 原样抛出，不移动文件。
- 保留上一轮的损坏恢复行为；新增“锁定/非损坏错误不隔离”回归测试。

## Capabilities

### New Capabilities

（无，修改 `storage-corruption-recovery`）

### Modified Capabilities

- `storage-corruption-recovery`: 明确仅对损坏类错误隔离，锁/权限错误不得触发文件移动。

## Impact

- 后端：`backend/loglayer/sqlite_resilience.py`、`backend/loglayer/workspace_store.py`、`backend/loglayer/metadata_cache.py`
- 测试：`tests/unit/test_sqlite_corruption_recovery.py`
