# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `UnifiedPanel.test.tsx` 4 例：分区标题键盘折叠、最近文件键盘打开、历史文件键盘打开/删除、浏览并打开按钮文案与类型；修复前 4 例均失败。

## 2. 实现

- [x] 2.1 分区标题补 role/tabIndex/aria-expanded 与 Enter/Space；最近文件标题拆分清空按钮。
- [x] 2.2 最近/历史行补键盘激活与焦点；移除按钮补 type/aria-label；浏览并打开按钮移除英文后缀并补 type。

## 3. 验证

- [x] 3.1 目标测试、全量 vitest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-sidebar-keyboard-a11y --strict` 通过并归档。
