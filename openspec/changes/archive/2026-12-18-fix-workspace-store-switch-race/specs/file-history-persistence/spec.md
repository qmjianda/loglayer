# Spec Delta

## ADDED Requirements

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
