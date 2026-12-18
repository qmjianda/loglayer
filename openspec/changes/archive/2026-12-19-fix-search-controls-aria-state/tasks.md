# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `FormAccessibility.test.tsx` 扩展：SearchInput 开关 type/aria-pressed/点击、SearchPanel 开关名称/状态/type、历史删除按钮可访问名称（修复前 3 例失败）。
- [x] 1.2 `EditorFindWidget.test.tsx` 扩展：选项开关/模式/导航按钮语义、状态与可访问名称（修复前 1 例失败）。

## 2. 实现

- [x] 2.1 SearchInput 开关补 type/aria-pressed，装饰 SVG 加 aria-hidden。
- [x] 2.2 SearchPanel 开关与图标按钮补 type/aria-label/aria-pressed，历史删除按钮补名称；EditorFindWidget 开关与模式/导航按钮补齐语义。

## 3. 验证

- [x] 3.1 目标测试、全量 vitest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-search-controls-aria-state --strict` 通过并归档。
