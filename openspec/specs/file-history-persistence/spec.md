# file-history-persistence Specification

## Purpose
TBD - created by change vfs-sqlite-cache. Update Purpose after archive.

## Requirements

### Requirement: 文件历史完整保留

系统 SHALL 将打开过的文件记录完整保留在 `WorkspaceConfig.files[]` 中，永不删除。

#### Scenario: 关闭文件后记录保留

- **WHEN** 用户主动关闭一个面板或文件
- **THEN** 该文件仍保留在 `files[]` 中
- **AND** 其 `wasOpen` 标记被置为 `false`

#### Scenario: 历史文件不自动打开

- **WHEN** 用户再次进入该文件所在的项目目录
- **THEN** 仅 `wasOpen=true` 的文件被自动恢复打开
- **AND** `wasOpen=false` 的历史文件出现在文件列表中，但不自动打开

### Requirement: wasOpen 标记反映编辑区状态

系统 SHALL 在保存配置时，依据文件是否仍打开在编辑区设置 `wasOpen`。

#### Scenario: 文件保持打开

- **WHEN** 用户查看文件后不关闭，直接切换项目目录
- **THEN** 保存配置时该文件 `wasOpen=true`
- **AND** 再次进入该项目时自动恢复该文件

#### Scenario: 文件被关闭

- **WHEN** 用户主动关闭文件
- **THEN** 保存配置时该文件 `wasOpen=false`
- **AND** 再次进入项目时不自动恢复

### Requirement: 配置持久化文件历史

系统 SHALL 将文件历史持久化到统一工作区存储（原 `.loglayer/config.json`），且经统一底座读写，不再直接操作手写 JSON 文件。旧 `config.json` 数据废弃删除，不迁移。

#### Scenario: 文件历史写入统一存储

- **WHEN** 用户打开/关闭文件导致历史变化
- **THEN** 文件历史（含 `wasOpen`）经统一持久化底座原子写入
- **AND** 旧 `config.json` 不再作为写入目标，且启动时被移除

#### Scenario: 旧 config 数据废弃

- **WHEN** 打开含旧 `config.json` 的工作区
- **THEN** 旧文件历史数据不迁移、被删除
- **AND** 文件历史从空开始，由新统一存储接管

#### Scenario: 保存配置

- **WHEN** 工作区配置被保存
- **THEN** `files[]` 中每个文件包含 `path`、`layers`、`wasOpen`
- **AND** 已关闭的文件以 `wasOpen=false` 保留

#### Scenario: 恢复配置

- **WHEN** 工作区配置被加载
- **THEN** 系统仅自动打开 `wasOpen=true` 的文件
- **AND** 全部历史文件（含 `wasOpen=false`）进入文件列表

### Requirement: 文件历史读取接口

系统 SHALL 提供经统一存储读取文件历史的能力，供工作区恢复时获取 `wasOpen=true` 的文件列表。

#### Scenario: 恢复打开文件

- **WHEN** 用户重新进入工作区
- **THEN** 系统从统一存储读取文件历史
- **AND** 恢复所有 `wasOpen=true` 的文件

### Requirement: 工作区统一存储 API 并发切换安全

工作区统一存储的读写入口（KV 状态读写、文件历史读写/删除、workspace config 保存/加载、书签持久化/恢复/归档）SHALL 在持有 `FileBridge._workspace_lock` 期间完成“获取当前 WorkspaceStore + 执行操作”。并发 `set_workspace_dir` MUST 等待进行中的工作区存储操作结束后再关闭旧 `WorkspaceStore` 连接；`_get_workspace_store`/`_current_workspace_store` 本身 MUST 串行化，避免并发首次访问创建多个 store 连接。

#### Scenario: 写工作区 KV 期间切换工作区

- **WHEN** 线程 A 正在 `set_workspace_state(ws1, key, value)` 写入，线程 B 同时调用 `set_workspace_dir(ws2)`
- **THEN** 线程 B 等待线程 A 写入完成后再关闭 ws1 连接并切换到 ws2
- **AND** 线程 A 调用返回 True，不出现 `NoneType`/已关闭连接异常
- **AND** 切换完成后 `ws1` 中该 key 的值可正确回读

#### Scenario: 文件历史/配置/书签读写并发切换

- **WHEN** 保存或读取 workspace config、文件历史、书签期间发生并发工作区切换
- **THEN** 操作使用一致的工作区 store 完成，不抛已关闭数据库异常，不丢失已提交数据

#### Scenario: 并发首次获取工作区存储

- **WHEN** 多个请求线程在无当前 store 时并发访问同一工作区
- **THEN** 仅创建一个当前 WorkspaceStore，所有请求串行使用同一实例
