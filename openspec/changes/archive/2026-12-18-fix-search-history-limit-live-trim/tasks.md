# Tasks

## 1. 验收测试（先红）

- [x] 1.1 会话内降低上限后立即截断并写回存储（修复前保持 8 条 → 红）。

## 2. 实现

- [x] 2.1 useSearchHistory 上限变化 effect 截断当前列表。

## 3. 验证

- [x] 3.1 目标 vitest、changed-line coverage 通过。
- [x] 3.2 tsc、lint、format:check、build、全量 pytest/ruff 通过。
- [x] 3.3 全量 vitest、相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-search-history-limit-live-trim --strict` 通过并归档。
