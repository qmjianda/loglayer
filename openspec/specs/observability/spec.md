# observability Specification

## Purpose
TBD - created by archiving change logviewer-architecture-revamp. Update Purpose after archive.

## Requirements

### Requirement: 后端管线阶段计时
系统 SHALL 记录后端管线各阶段（过滤、转换、搜索、索引）的耗时，并可通过诊断接口获取。

#### Scenario: 查看搜索耗时
- **WHEN** 前端请求诊断数据
- **THEN** 返回搜索匹配计算耗时等各阶段耗时数据

#### Scenario: 查看过滤管线耗时
- **WHEN** 一次过滤管线执行完成
- **THEN** 该次管线的过滤耗时被记录并可供查询

### Requirement: 缓存命中统计
系统 SHALL 记录缓存命中/未命中统计（按缓存来源：内存 LRU、SQLite、实际计算），并可查询，作为缓存设计有效性的依据。

#### Scenario: 查看缓存命中率
- **WHEN** 前端请求诊断数据
- **THEN** 返回各缓存 key 的命中/未命中次数与来源

#### Scenario: 缓存来源可区分
- **WHEN** 某次搜索结果被读取
- **THEN** 统计中可区分其来自内存缓存、SQLite 缓存还是重新计算

### Requirement: 前端 per-tab 状态快照
系统 SHALL 提供前端诊断视图（Debug overlay），展示每个面板的搜索状态（搜索词、配置、当前匹配位置、匹配数）与最近事件流。

#### Scenario: 查看面板搜索状态
- **WHEN** 用户打开 Debug overlay
- **THEN** 每个面板的搜索词、配置、当前匹配位置与匹配数可见

#### Scenario: 查看事件流
- **WHEN** 用户打开 Debug overlay
- **THEN** 显示最近的关键事件（管线完成、搜索就绪、状态变更）及时间顺序

### Requirement: 诊断入口可开关
系统 SHALL 提供可开关的诊断入口（如快捷键），诊断功能不常驻 UI、不影响正常使用。

#### Scenario: 快捷键开关诊断
- **WHEN** 用户按下诊断快捷键
- **THEN** Debug overlay 显示或隐藏

#### Scenario: 诊断不干扰主界面
- **WHEN** Debug overlay 未打开
- **THEN** 主界面不渲染任何诊断 UI，不影响性能与交互

### Requirement: 诊断接口并发安全快照

`get_diagnostics` SHALL 在并发打开/关闭文件、管线提交与 worker 更新时间期间返回稳定 JSON 快照，不得因会话表变动、会话属性并发置空或计时字典并发写入而抛异常。实现 MUST 先复制会话表条目再遍历，并在每个会话的 `read_lock` 内一次性读取可空会话属性与复制计时数据。

#### Scenario: 遍历期间会话表变动

- **WHEN** `get_diagnostics` 遍历期间另一个文件会话被并发加入或移除
- **THEN** 调用不抛 `RuntimeError`，返回的 `sessions` 为遍历开始时的条目快照

#### Scenario: 管线提交并发置空匹配集

- **WHEN** 管线线程在诊断读取 `search_matches` 期间将其由数组置为 `None`
- **THEN** 诊断对已读取引用计算出匹配数（或 0）而不抛 `TypeError`

#### Scenario: worker 计时字典并发更新

- **WHEN** 诊断返回期间 pipeline worker 继续写入 `timing` 字段
- **THEN** 序列化读取的是稳定副本，响应结构与字段保持不变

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
