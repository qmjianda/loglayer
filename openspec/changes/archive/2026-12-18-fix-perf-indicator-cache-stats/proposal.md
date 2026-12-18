# Proposal

## Why

调试模式性能指示器固定展示 `cacheUsed/cacheTotal`（如 `0/5000`）：

- `LogViewer` 调用 `useVirtualScroll` 只取 `metrics`，从未调用 `updateCacheStats`，指示器中的缓存计数永远停留在初始值 0，与实际 `bridgedLines` 行缓存无关，D13 准确性不达标；
- `StatusBar` 还残留未使用的 `PerformanceIndicator` import、`PerformanceMetrics` 类型导入、`performanceMetrics` prop、`useSettings` 调用与 `showPerformance` 变量（App 不传入该 prop），属于死代码与无效设置订阅。

## What Changes

- `LogViewer` 解构 `updateCacheStats`，在 `debugMode` 开启且 `bridgedLines.size` 变化时同步当前缓存行数到性能指示器；调试模式关闭时不调用（零开销）。
- 清理 `StatusBar` 未使用的性能指标相关 import/prop/useSettings/showPerformance 死代码。
- 新增 `LogViewer.debugPerf.test.tsx`：调试模式开启调用 `updateCacheStats(0)`、关闭不调用。

## Capabilities

### Modified Capabilities

- `observability`：补充调试性能指示器缓存计数与实际行缓存同步的准确性契约。

## Impact

- 前端：`frontend/src/components/LogViewer.tsx`、`frontend/src/components/StatusBar.tsx`、`frontend/src/components/LogViewer.debugPerf.test.tsx`。
