# file-open-performance Delta

## REMOVED Requirements

### Requirement: Log level stats computed in a single ripgrep pass
**Reason**: `ripgrep` 子进程运行时依赖被原生执行引擎取代，级别统计由同一引擎单次扫描完成。
**Migration**: 由本文件新增的“原生单次扫描的阶段统计与打开预算”约束；统计结果 JSON 形状 `{LEVEL: count}` 保持不变。

### Requirement: Stats are not fetched before file indexing completes
**Reason**: 前端改为订阅版本化快照并在文件就绪后按需取统计，不再以旧 `fileLoaded` 信号作为唯一时序约定。
**Migration**: 由“文件就绪与统计结果按提交版本各交付一次”及 `revisioned-workspace-state` 的版本化事件规则约束。

### Requirement: WebSocket signal callbacks registered exactly once
**Reason**: 单一 REST/WS 双协议改为类型化 RPC 后不再以旧 WebSocket 信号名称交付状态。
**Migration**: 由 `revisioned-workspace-state` 的单一类型化 RPC 与事件订阅语义约束，事件仍要求每次提交仅交付一次。

### Requirement: Cache-hit open reuses stored file hash
**Reason**: 持久化元数据缓存与文件哈希命中路径被移除，打开文件直接基于当前不可变源版本构建索引。
**Migration**: 由 `native-log-engine` 的打开/索引性能预算与 `index-metadata-cache` 的“无持久化派生索引”约束。

## ADDED Requirements

### Requirement: 原生单次扫描的阶段统计与打开预算

系统 SHALL 在打开文件并完成索引的同一原生扫描阶段计算日志级别统计，返回保持 `{ERROR, WARN, INFO, DEBUG, TRACE, FATAL}` 结构的计数；在参考环境的 1.3GB fixture 上打开到完整索引可用 MUST 不超过 0.5 秒，统计 MUST 不触发对同一文件的全量二次扫描。

#### Scenario: 打开时完成级别统计

- **WHEN** 用户首次打开一个包含已知各日志级别数量的 1.3GB 文件
- **THEN** 索引完成后可直接获得六个级别的正确计数
- **AND** 不启动外部 `ripgrep` 进程，也不对文件进行第二次全量扫描

#### Scenario: 无匹配级别

- **WHEN** 文件不包含任何可识别的日志级别关键字
- **THEN** 六个级别计数均为 0 且不报错

### Requirement: 文件就绪与统计结果按提交版本各交付一次

状态提交后，系统 SHALL 为每个源版本只交付一次“文件就绪”事件，并按当前请求返回对应版本的级别统计；同一版本的就绪/统计事件 MUST NOT 因重复订阅或重放被客户端应用多次，前端 MUST NOT 在文件就绪前读取该版本统计。

#### Scenario: 单次打开的事件计数

- **WHEN** 用户首次打开文件并等待就绪与统计返回
- **THEN** 前端对应该版本各收到一次就绪通知与统计结果
- **AND** 不重复请求或重复应用统计

#### Scenario: 追加产生新版本

- **WHEN** 文件追加后发布新源版本
- **THEN** 仅旧版本的统计不再用于新版本，新版本就绪后按增量得到更新统计
