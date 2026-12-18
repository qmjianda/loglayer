# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `CommandPalette.test.tsx` 新增长列表 ArrowDown 后选中项调用 `scrollIntoView({block:'nearest'})` 用例（修复前 0 次调用失败）。

## 2. 实现

- [x] 2.1 命令按钮登记 `itemRefs`，effect 跟随 `selectedIndex/filteredCommands/isOpen` 滚动选中项。

## 3. 验证

- [x] 3.1 目标测试、全量 vitest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-command-palette-scroll-selection --strict` 通过并归档。
