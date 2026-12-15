# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `test_sqlite_corruption_recovery.py` 增加：
  - monkeypatch `sqlite3.connect` 抛 `OperationalError("database is locked")` 时 WorkspaceStore 抛错且不产生 `.corrupt-*`、原文件保留。
  - 非损坏 `DatabaseError` 同样不隔离。
  - 既有损坏场景仍隔离重建。
- [x] 1.2 运行目标测试确认失败（红）。

## 2. 实现

- [x] 2.1 `sqlite_resilience.is_corruption_error` 消息白名单。
- [x] 2.2 两个存储类仅在损坏错误时隔离；其它错误重新抛出。
- [x] 2.3 更新 OpenSpec 主规范（修改既有能力）。

## 3. 验证与收尾

- [x] 3.1 目标测试先红后绿；全量 `python3 -m pytest -q` 连续两次通过
- [x] 3.2 `ruff check backend tests tools`
- [x] 3.3 `openspec-cn validate fix-sqlite-lock-safety --strict` 并归档
