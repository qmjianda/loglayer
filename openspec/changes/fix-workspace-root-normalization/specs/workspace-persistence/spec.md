# Spec Delta

## ADDED Requirements

### Requirement: 工作区根路径归一化保证等价路径共享持久化文档

宿主接收工作区 `folder_path` 或从打开文件推导工作区根时，MUST 先归一为绝对词法路径（相对路径基于当前目录、消除 `.` 与 `..`，不解析符号链接）：`workspace_root_for_read`、`workspace_root_for`、`set_workspace_dir` 与打开文件会话的 `target_workspace` 必须使用同一归一化结果。等价的路径写法（如 `/ws` 与 `/ws/sub/..`）MUST 映射到同一内存文档缓存键与磁盘 `.loglayer/workspace.json`，通过一个写法写入的 KV 状态 MUST 能被另一写法读取且后续写入不得互相覆盖丢失。

#### Scenario: 等价路径互读并共享缓存

- **WHEN** 先经 `/tmp/ws` 写入 `a=1`，再经 `/tmp/ws/sub/..` 写入 `b=2`
- **THEN** 经 `/tmp/ws` 读取 `b` 返回 `"2"`，经 `/tmp/ws/sub/..` 读取 `a` 返回 `"1"`

#### Scenario: 后续写入不丢失另一路径数据

- **WHEN** 上述写入后再经 `/tmp/ws` 写入 `c=3` 并重启状态实例
- **THEN** 重新读取 `b=2` 与 `c=3` 均存在
