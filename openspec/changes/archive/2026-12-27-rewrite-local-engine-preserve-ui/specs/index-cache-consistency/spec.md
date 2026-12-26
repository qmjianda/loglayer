# index-cache-consistency Delta

## REMOVED Requirements

### Requirement: 索引缓存必须绑定索引快照
**Reason**: 持久化索引缓存与文件哈希命中校验被移除；索引只存在于不可变源版本的内存实例中。
**Migration**: 由本文件“不可变源版本保证派生结果一致性”与 `search-and-pipeline-cache` 约束。

### Requirement: 派生结果缓存绑定计算时的快照
**Reason**: 结果不再以独立缓存文件跨版本复用；结果键直接包含源版本。
**Migration**: 由“不可变源版本保证派生结果一致性”约束。

### Requirement: 后台缓存写回与工作区切换隔离
**Reason**: 不再存在后台 SQLite 缓存写回。
**Migration**: 由 `revisioned-workspace-state` 的单写者提交与版本栅栏约束。

### Requirement: 索引完成信号期间关闭文件不影响快照写回
**Reason**: `fileLoaded` 信号后的异步缓存写回路径被移除，结果仅在版本仍活动时提交。
**Migration**: 由 `revisioned-workspace-state` 的“并发文件生命周期安全”约束。

### Requirement: open_file 缓存读取与工作区切换串行化
**Reason**: 打开流程不再读取 SQLite 缓存；跨工作区串行化由单写者命令循环取代。
**Migration**: 由 `revisioned-workspace-state` 的命令原子提交与切换语义约束。

### Requirement: 管线 CacheStore 访问与并发工作区切换串行化
**Reason**: `CacheStore` 与 `_workspace_lock` 管理路径被移除。
**Migration**: 由 `revisioned-workspace-state` 的状态所有权与结果丢弃约束。

## ADDED Requirements

### Requirement: 不可变源版本保证派生结果一致性

系统 SHALL 使每个派生结果明确属于生成时的不可变源版本；任何结果 MUST NOT 被应用到另一源版本、另一会话或另一工作区。版本、编码或工作区变化后，旧任务结果 MUST 被丢弃；并发访问 MUST 由所有权与版本校验保护，不得依赖手写互斥锁避免竞争。

#### Scenario: 扫描期间文件追加

- **WHEN** 索引或查询基于版本 V 开始，扫描期间文件被追加为版本 V2
- **THEN** V 的结果只能保留为 V 的历史结果或在切换后丢弃
- **AND** 当前打开视图返回 V2 的内容，不出现旧行数或旧匹配

#### Scenario: 并发工作区切换

- **WHEN** 工作区 A 的文件任务运行期间切换到工作区 B，随后任务完成
- **THEN** 任务结果被丢弃，不写入或显示在工作区 B
- **AND** 不抛出已关闭资源或空引用异常

#### Scenario: 同大小内容改写

- **WHEN** 文件被改写为字节数相同但内容不同的版本
- **THEN** 新版本索引与结果重新构建，旧版本结果不被命中
