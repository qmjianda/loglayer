# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `SearchResultsPanel.test.tsx`：pipelineRevision 变化后重新请求结果页并刷新 hidden 状态/禁用点击。

## 2. 实现

- [x] 2.1 App 维护激活文件 pipelineRevision，SidebarView 透传，SearchResultsPanel 将其纳入 reset/load 依赖。

## 3. 验证

- [x] 3.1 目标 vitest、tsc、lint、format:check、build 全绿。
- [x] 3.2 全量 vitest、pytest、ruff 全绿。
- [x] 3.3 相关 e2e（搜索/分析工作流）通过。
- [x] 3.4 `openspec-cn validate fix-search-results-layer-refresh --strict` 通过并归档。
