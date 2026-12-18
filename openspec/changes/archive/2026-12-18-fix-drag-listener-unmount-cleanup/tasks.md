# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `useGlobalDrag` 单测覆盖移动/结束/卸载/重复开始。
- [x] 1.2 SidebarView / InspectorDock / InspectorPanel / EditorFindWidget 拖拽中卸载清理监听（修复前红）。
- [x] 1.3 目标测试确认先红。

## 2. 实现

- [x] 2.1 新增 useGlobalDrag hook 并接入 4 个组件。

## 3. 验证

- [x] 3.1 目标 vitest、changed-line coverage 通过。
- [x] 3.2 tsc、lint、format:check、build、全量 pytest/ruff 通过。
- [x] 3.3 全量 vitest、相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-drag-listener-unmount-cleanup --strict` 通过并归档。
