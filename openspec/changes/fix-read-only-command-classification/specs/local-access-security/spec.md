# Spec Delta

## ADDED Requirements

### Requirement: 只读模式门禁与执行路由分类分离

只读模式是否为显式写入命令 MUST 由独立门禁判定，不得复用「是否走无锁读路径/actor」的执行路由分类。只读模式 MUST 拒绝且仅拒绝会产生持久化或文件系统写入的命令：`export_logs`、`convert_invalid_log`、`cancel_invalid_log_conversion`、工作区状态/文件写与删除、保存工作区配置、书签切换/清空/注释更新、缓存配置更新/清理、并发配置更新。`get_snapshot`、`ready`、`open_file`/`close_file`/`cli_open_paths`、`open_workspace`、`set_file_encoding`、`apply_view`、`set_decorations`、`search`、`check_file_watch` 等读取/计算/会话内命令 MUST 保持可用。

#### Scenario: 只读模式仍可打开与检索日志

- **WHEN** 以只读模式连接 RPC，依次发送 `get_snapshot`、`open_file`、`search`、`apply_view`、`check_file_watch`
- **THEN** 这些命令成功执行并返回快照/文件信息/搜索结果
- **AND** 不因只读门禁返回 Unauthorized

#### Scenario: 只读模式拒绝导出到文件

- **WHEN** 只读模式下发送 `export_logs` 指向一个可写输出路径
- **THEN** 返回 `Unauthorized` 结构化错误
- **AND** 输出路径不生成文件

#### Scenario: 只读模式仍拒绝显式持久化写入

- **WHEN** 只读模式下发送书签写入、工作区状态写入、缓存清理、并发配置更新或非法日志转换命令
- **THEN** 均返回 `Unauthorized`
- **AND** 不产生持久化副作用

#### Scenario: 非只读模式不受影响

- **WHEN** 未启用只读模式
- **THEN** 显式写入命令按正常权限与路径白名单校验执行
