# Tasks

## 1. 验收测试（先红）

- [x] 1.1 加载历史按 settings.searchHistoryLimit 截断并回写存储。
- [x] 1.2 会话内修改上限后下一次 addToHistory 立即按新上限截断。
- [x] 1.3 目标测试确认先红。

## 2. 实现

- [x] 2.1 加载截断 + 实时读取上限，移除 limitRef。

## 3. 验证

- [x] 3.1 目标 vitest、changed-line coverage 通过。
- [x] 3.2 tsc、lint、format:check、build、全量 pytest/ruff 通过。
- [x] 3.3 全量 vitest、相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-search-history-limit-enforcement --strict` 通过并归档。
