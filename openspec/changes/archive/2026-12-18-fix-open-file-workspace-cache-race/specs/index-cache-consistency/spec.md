# Spec Delta

## ADDED Requirements

### Requirement: open_file 缓存读取与工作区切换串行化

`FileBridge` 对工作区切换与缓存生命周期 SHALL 使用统一互斥锁：`set_workspace_dir`、`_ensure_cache` 与 `open_file` 中“初始化工作区 + 读取缓存偏移”段 MUST 串行执行。并发 `set_workspace_dir`（如自动保存/布局保存触发工作区写接口）MUST 等待进行中的 `open_file` 缓存查询结束，不得关闭正在使用的 SQLite 缓存连接或导致 `open_file` 返回 False；切换完成后后续操作使用新工作区缓存。

#### Scenario: open_file 查询缓存期间切换工作区

- **WHEN** 文件 A 正在 `open_file` 的 `get_offsets` 缓存查询阶段，另一线程调用 `set_workspace_dir(ws2)`
- **THEN** `set_workspace_dir` 等待查询完成后再关闭旧缓存并切换到 ws2
- **AND** `open_file` 返回 True 且建立会话，不出现 `NoneType`/已关闭连接异常
- **AND** 切换最终完成，`_workspace_dir` 指向 ws2

#### Scenario: 已有会话与缓存命中不受影响

- **WHEN** 顺序执行 `set_workspace_dir` 后打开文件并命中缓存
- **THEN** 仍从对应工作区缓存读取偏移并正确建立会话
