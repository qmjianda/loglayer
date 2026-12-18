# Spec Delta

## ADDED Requirements

### Requirement: 调试性能指示器缓存计数准确同步

调试模式开启时，`LogViewer` SHALL 在已缓存行集合大小变化时调用 `updateCacheStats`，使性能指示器的缓存计数反映当前实际 `bridgedLines` 行缓存大小（上限沿用 `LOG_VIEWER.MAX_CACHED_LINES`）；调试模式关闭时 MUST NOT 调用 `updateCacheStats`。`StatusBar` MUST NOT 保留未使用的性能指标 prop/导入或无效的设置订阅。

#### Scenario: 调试模式开启显示实际缓存行数

- **WHEN** 设置 `debugMode=true` 并渲染 LogViewer（初始尚无已缓存行）
- **THEN** 调用 `updateCacheStats(0)`，性能指示器展示的已用缓存与当前行缓存一致

#### Scenario: 调试模式关闭零开销

- **WHEN** 设置 `debugMode=false` 并渲染 LogViewer
- **THEN** 不调用 `updateCacheStats`

#### Scenario: StatusBar 无死性能指标代码

- **WHEN** 查看 StatusBar 组件源码/类型
- **THEN** 不存在 `performanceMetrics` prop、`showPerformance` 变量、`PerformanceIndicator` 导入或仅为该未用值订阅的 `useSettings` 调用
