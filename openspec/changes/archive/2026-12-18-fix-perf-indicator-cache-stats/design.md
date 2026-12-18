# Design

## Context

`useVirtualScroll` 暴露 `updateCacheStats(used, total)` 更新 `metrics.cacheUsed/cacheTotal`，但唯一渲染 `PerformanceIndicator` 的 `LogViewer` 未接线，导致缓存计数恒为初始值。`StatusBar` 曾有性能展示位，迁移到 LogViewer 后遗留未使用的 prop/import/context 订阅。

## Decisions

- `LogViewer` 从 hook 解构 `updateCacheStats` 并新增 effect：`if (!debugMode) return; updateCacheStats(bridgedLines.size);`，依赖 `[bridgedLines.size, debugMode, updateCacheStats]`。行缓存大小变化时自动刷新；debugMode 默认 false 时 effect 直接返回零开销。
- `cacheTotal` 沿用 hook 默认 `LOG_VIEWER.MAX_CACHED_LINES`（5000），不改变指示器展示格式。
- 删除 `StatusBar` 中未使用的 `PerformanceIndicator`/`PerformanceMetrics` 导入、`performanceMetrics` prop、`useSettings` 调用及 `showPerformance`，避免死代码与多余 context 订阅；StatusBar 既有 props 测试不受影响。

## Risks

- 低风险：仅在调试模式开启且已缓存行数变化时触发一次轻量 setState；关闭调试模式无额外开销。新增 LogViewer 测试与 StatusBar/PerformanceIndicator 既有测试覆盖。
