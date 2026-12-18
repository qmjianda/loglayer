# Tasks

## 1. 验收测试（先红）

- [x] 1.1 EditorFindWidget Alt+C/W/R 切换配置并阻止默认输入（修复前不触发 → 红）。
- [x] 1.2 SearchPanel Alt+C/W/R 切换配置并阻止默认输入（修复前 defaultPrevented=false → 红）。

## 2. 实现

- [x] 2.1 EditorFindWidget 增加 Alt 快捷键处理；SearchPanel 补 preventDefault。

## 3. 验证

- [x] 3.1 目标 vitest、changed-line coverage 通过。
- [x] 3.2 tsc、lint、format:check、build、全量 pytest/ruff 通过。
- [x] 3.3 全量 vitest、相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-find-widget-alt-shortcuts --strict` 通过并归档。
