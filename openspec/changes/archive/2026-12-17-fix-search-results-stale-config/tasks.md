# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `SearchResultsPanel.test.tsx`：同 query 修改 regex 且 matchCount 从 500 变 1，重置并重新请求第一页，展示 `1 / 1` 且旧行消失。
- [x] 1.2 运行确认失败（红）。

## 2. 实现

- [x] 2.1 按搜索配置 key 重置结果；matchCount 收缩时重置。
- [x] 2.2 保持 matchCount 增大/翻页行为不变。

## 3. 验证

- [x] 3.1 目标 vitest、tsc、lint、format:check、build 全绿。
- [x] 3.2 全量 vitest、pytest、ruff 全绿。
- [x] 3.3 相关 e2e（搜索/分析工作流）通过。
- [x] 3.4 `openspec-cn validate fix-search-results-stale-config --strict` 通过并归档。
