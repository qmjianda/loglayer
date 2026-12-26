# index-metadata-cache Delta

## REMOVED Requirements

### Requirement: SQLite 元数据缓存
**Reason**: 行偏移索引改为按需构建的稀疏块行目录，不再持久化到 `.loglayer/cache.db`。
**Migration**: 由本文件新增的“派生索引与结果不持久化”及 `native-log-engine` 打开预算约束。

### Requirement: 文件哈希快速校验
**Reason**: 文件哈希缓存有效性与失效路径被不可变源版本取代。
**Migration**: 由 `native-log-engine` 的源版本不可变与 watch 新版本语义约束。

### Requirement: 超大日志分块压缩存储
**Reason**: 不再存储全量压缩行偏移数组。
**Migration**: 由 `native-log-engine` 的稀疏块目录与内存预算约束。

### Requirement: 过滤结果缓存
**Reason**: 过滤结果不再持久化到 SQLite。
**Migration**: 由 `search-and-pipeline-cache` 的版本化内存结果复用约束。

### Requirement: 搜索匹配缓存
**Reason**: 搜索匹配不再持久化到 SQLite。
**Migration**: 由 `search-and-pipeline-cache` 的版本化内存结果复用约束。

### Requirement: 缓存条目 LRU 淘汰
**Reason**: 两级磁盘/内存缓存模型被单一内存结果预算取代。
**Migration**: 由 `cache-lru-eviction` 更新后的内存结果缓存淘汰要求约束。

## ADDED Requirements

### Requirement: 派生索引与结果不持久化

系统 MUST NOT 将行偏移索引、过滤结果或搜索结果持久化到 SQLite 或磁盘派生缓存；打开文件时 MUST 在当前源版本上重建派生索引并满足 `native-log-engine` 的性能预算，升级后旧 `.loglayer/cache.db` MUST 不再被读取或作为正确性依据。

#### Scenario: 重开文件不产生派生缓存数据库

- **WHEN** 用户打开文件、关闭应用并再次启动后重新打开该文件
- **THEN** 派生索引在内存中按当前内容重建
- **AND** 不创建、不读取也不依赖 `.loglayer/cache.db`

#### Scenario: 重开前文件已变化

- **WHEN** 文件在关闭后被改写再重新打开
- **THEN** 新打开结果基于最新内容，不出现旧索引命中的陈旧行数

#### Scenario: 遗留缓存文件存在

- **WHEN** 工作区目录中遗留旧版本 `.loglayer/cache.db`
- **THEN** 新引擎忽略该文件并正常工作
- **AND** 清理该遗留派生文件不损失任何用户持久化状态
