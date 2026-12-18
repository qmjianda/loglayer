# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `InspectorPanel.test.tsx`：折叠标题 button 角色/aria-expanded/Enter-Space 切换与焦点保持（修复前失败）。
- [x] 1.2 `InspectorBookmarks.test.tsx`：书签条目 Enter/Space 跳转、删除按钮类型/名称/不触发跳转（修复前 2 例失败）。
- [x] 1.3 `SearchPanel.test.tsx`：搜索历史条目键盘选择、删除按钮不触发搜索（修复前失败）。
- [x] 1.4 `utils/keyboard.test.ts`：共享 `handleActivationKey` 行为覆盖。

## 2. 实现

- [x] 2.1 抽取共享 `handleActivationKey` 并让 `UnifiedPanel` 复用。
- [x] 2.2 `InspectorPanel` 稳定 `SectionHeader`、补折叠标题/书签标题键盘语义。
- [x] 2.3 `InspectorBookmarks` 与 `SearchPanel` 历史条目补按钮角色/键盘激活与删除按钮隔离。

## 3. 验证

- [x] 3.1 目标测试、全量 vitest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-inspector-history-keyboard-a11y --strict` 通过并归档。
