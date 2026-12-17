# Tasks

## 1. 验收测试（先红）

- [x] 1.1 input/textarea/select/contentEditable 内 F2 不触发书签导航且不 preventDefault。
- [x] 1.2 已 defaultPrevented 的 F2 不重复触发全局书签导航。
- [x] 1.3 普通区域 F2/Shift+F2 正常导航。
- [x] 1.4 目标测试确认先红。

## 2. 实现

- [x] 2.1 新增共享输入态判断并接入 useBookmarkLogic/useUIState/useCommands。

## 3. 验证

- [x] 3.1 目标 vitest、changed-line coverage 通过。
- [x] 3.2 tsc、lint、format:check、build、全量 pytest/ruff 通过。
- [x] 3.3 全量 vitest、相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-bookmark-f2-shortcut-guard --strict` 通过并归档。
