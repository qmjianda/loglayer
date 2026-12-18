# Tasks

## 1. 验收测试（先红）

- [x] 1.1 调试模式开启时 LogViewer 向性能指示器同步当前缓存行数（修复前未调用失败）。
- [x] 1.2 调试模式关闭时不调用 updateCacheStats。

## 2. 实现

- [x] 2.1 LogViewer 接线 updateCacheStats 随 bridgedLines.size 更新；清理 StatusBar 死性能指标 prop/import/useSettings。

## 3. 验证

- [x] 3.1 目标 vitest、全量 vitest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-perf-indicator-cache-stats --strict` 通过并归档。
