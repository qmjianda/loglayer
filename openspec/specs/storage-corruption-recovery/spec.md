# storage-corruption-recovery Specification

## Purpose

`workspace.db` / `cache.db` 损坏（非 SQLite 内容）时自动把主库与 `-wal`/`-shm` 隔离为 `<db>.corrupt-<timestamp>` 并重建连接；有效数据库不误隔离，工作区仍可正常打开日志。

## Requirements

### Requirement: 损坏的 SQLite 存储自动隔离并重建

`WorkspaceStore` 与 `SqliteMetadataCache` 初始化时若遇到**明确表示文件损坏**的 `sqlite3.DatabaseError`（消息包含 `file is not a database`、`database disk image is malformed`、`malformed database schema` 或 `file is encrypted or is not a database`），SHALL 关闭连接、把主库及 `-wal`/`-shm` 移动到 `<db>.corrupt-<timestamp>`（冲突时追加序号），然后重新建库并继续初始化。锁定、权限、只读或其它非损坏错误 MUST 原样抛出，MUST NOT 移动数据库文件。损坏文件 MUST 保留；有效数据库 MUST NOT 被隔离。

#### Scenario: workspace.db 损坏

- **WHEN** `.loglayer/workspace.db` 内容不是有效 SQLite
- **THEN** `WorkspaceStore` 初始化成功，可正常 KV 读写，原文件出现在 `workspace.db.corrupt-*`

#### Scenario: cache.db 损坏

- **WHEN** `.loglayer/cache.db` 内容不是有效 SQLite
- **THEN** `SqliteMetadataCache` 初始化成功，缓存读写正常，原文件出现在 `cache.db.corrupt-*`

#### Scenario: 两者同时损坏时打开日志

- **WHEN** 工作区同时存在损坏的 workspace.db 与 cache.db
- **THEN** `FileBridge.open_file` 成功、索引行数正确，两个损坏文件均被隔离

#### Scenario: 有效数据库

- **WHEN** 数据库有效且完整
- **THEN** 重开不产生 `.corrupt-*` 文件，已有数据保留

#### Scenario: 数据库被锁定

- **WHEN** 初始化时 SQLite 抛出 `OperationalError("database is locked")`
- **THEN** 异常向上抛出，数据库文件保持原位，不产生 `.corrupt-*`

#### Scenario: 权限错误

- **WHEN** 初始化因权限不足抛出 `unable to open database file`
- **THEN** 异常向上抛出，不移动文件
