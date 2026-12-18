# Tasks

## 1. 验收测试（先红）

- [x] 1.1 PerformanceIndicator 使用语义主题 token、不含硬编码白色类（修复前红）。

## 2. 实现

- [x] 2.1 PerformanceIndicator 改用明暗主题语义类，InspectorBookmarks 行 hover 改主题变量。

## 3. 验证

- [x] 3.1 目标 vitest、全量 vitest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-performance-indicator-theme-contrast --strict` 通过并归档。
