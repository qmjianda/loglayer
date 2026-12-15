# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `tests/unit/test_sqlite_corruption_recovery.py`：
  - 垃圾内容写入 `workspace.db` 后 `WorkspaceStore` 可初始化、可读写，原文件被隔离。
  - 垃圾内容写入 `cache.db` 后 `SqliteMetadataCache` 可初始化、可读写，原文件被隔离。
  - 两者同时损坏时 `FileBridge.open_file` 成功并索引出正确行数。
  - 有效数据库重开不产生隔离文件。
- [x] 1.2 运行目标测试确认失败（红）。

## 2. 实现

- [x] 2.1 新增 `sqlite_resilience.quarantine_database`：移动主库与 `-wal`/`-shm`，时间戳冲突时加序号。
- [x] 2.2 `WorkspaceStore` 初始化改为 `_open` + 一次隔离重建。
- [x] 2.3 `SqliteMetadataCache` 初始化同样处理；关闭连接时容忍空连接。
- [x] 2.4 恢复失败时不吞掉异常（保持可诊断）。

## 3. 验证与收尾

- [x] 3.1 目标测试先红后绿；全量 `python3 -m pytest -q` 连续两次通过
- [x] 3.2 `ruff check backend tests tools`
- [x] 3.3 `openspec-cn validate fix-corrupt-sqlite-recovery --strict` 并归档，主规范纳入同一 PR
