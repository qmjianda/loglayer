# index-metadata-cache Specification

## Purpose
TBD - created by change vfs-sqlite-cache. Update Purpose after archive.

## Requirements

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
