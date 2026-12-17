# Tasks

## 1. 验收测试（先红）

- [x] 1.1 BookmarkPopover Escape 不冒泡到 window。
- [x] 1.2 EditorGoToLineWidget Escape 不冒泡到 window。
- [x] 1.3 SearchPanel Escape 不冒泡到 window。
- [x] 1.4 useUIState 忽略 defaultPrevented 的 Escape。
- [x] 1.5 目标测试确认先红。

## 2. 实现

- [x] 2.1 三处局部 Escape stopPropagation；全局快捷键忽略 defaultPrevented。

## 3. 验证

- [x] 3.1 目标 vitest、changed-line coverage 通过。
- [x] 3.2 tsc、lint、format:check、build、全量 pytest/ruff 通过。
- [x] 3.3 全量 vitest、相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-escape-bubbling-isolation --strict` 通过并归档。
