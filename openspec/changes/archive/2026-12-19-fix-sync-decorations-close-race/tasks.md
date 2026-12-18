# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `tests/integration/test_sync_decorations_close_race.py`：同步线程暂停在发射信号屏障时，`close_file` 不应提前完成（修复前 0.3s 内返回导致断言失败）。

## 2. 实现

- [x] 2.1 `sync_decorations` 在 `session.read_lock` 内校验会话活跃并执行 `_sync_decorations_locked`。

## 3. 验证

- [x] 3.1 目标测试、全量 pytest、ruff、全量 vitest 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-sync-decorations-close-race --strict` 通过并归档。
