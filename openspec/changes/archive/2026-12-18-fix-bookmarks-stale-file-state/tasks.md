# Tasks

## 1. 验收测试（先红）

- [x] 1.1 A 已加载书签后切换到未缓存 B，B 返回前 bookmarks/previews 为空（修复前保留 A 数据 → 红）。

## 2. 实现

- [x] 2.1 fetchBookmarks 未命中缓存时清空书签与预览状态。

## 3. 验证

- [x] 3.1 目标 vitest、changed-line coverage 通过。
- [x] 3.2 tsc、lint、format:check、build、全量 pytest/ruff 通过。
- [x] 3.3 全量 vitest、相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-bookmarks-stale-file-state --strict` 通过并归档。
