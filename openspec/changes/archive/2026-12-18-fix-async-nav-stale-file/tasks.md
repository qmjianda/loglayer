# Tasks

## 1. 验收测试（先红）

- [x] 1.1 F2 导航等待期间切换文件，旧响应不更新新文件滚动/高亮（修复前调用 → 红）。
- [x] 1.2 书签跳转等待期间切换文件，旧响应不调用 onJump（修复前调用 → 红）。

## 2. 实现

- [x] 2.1 useBookmarkLogic 增加 cancelled 丢弃；useBookmarks.jumpTo 校验请求文件 id。

## 3. 验证

- [x] 3.1 目标 vitest、changed-line coverage 通过。
- [x] 3.2 tsc、lint、format:check、build、全量 pytest/ruff 通过。
- [x] 3.3 全量 vitest、相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-async-nav-stale-file --strict` 通过并归档。
