# Spec Delta

## ADDED Requirements

### Requirement: 路径白名单校验与执行使用同一 `~` 展开结果

本地宿主对所有接受文件系统路径的 RPC 命令（打开文件、列出目录/日志、工作区搜索根目录、导出输出路径、非法日志检查/转换、工作区状态/文件/配置读写与 `Ready` CLI 路径）MUST 在访问校验与实际文件系统操作之间使用同一 `~` 展开结果，支持 `~`、`~/...` 与 `~\...`（`HOME` 优先、`USERPROFILE` 回退）；校验通过后不得再以未展开的字面量路径执行。返回结果中的路径（导出结果路径、工作区搜索根、`Ready` 项）MUST 报告展开后的路径；工作区文档（`.loglayer/workspace.json`）MUST 写入展开后的工作区根。

#### Scenario: 带 `~` 的打开/搜索/导出成功

- **WHEN** 允许根目录为当前 HOME 且请求 `OpenFile(path="~/logs/app.log")`、`SearchWorkspace(root="~/logs")`、`ExportLogs(output_path="~/exports/out.txt")`
- **THEN** 全部成功，文件从 HOME 下读取、搜索结果根报告展开路径、导出文件实际写入 HOME 下的 `exports/out.txt`

#### Scenario: 工作区命令使用展开目录

- **WHEN** 请求 `PutWorkspaceState(folder_path="~/logs", ...)` 后 `GetWorkspaceState(folder_path="~/logs", ...)`
- **THEN** `.loglayer/workspace.json` 写入 HOME 下的 `logs` 目录且能读回相同值

#### Scenario: CLI 位置参数带 `~`

- **WHEN** `CliOpenPaths(paths=["~/logs/app.log"])` 后执行 `Ready`
- **THEN** 结果项 `ok=true` 且 `path` 为展开后的绝对路径

#### Scenario: 越界路径仍被拒绝

- **WHEN** 允许根目录限制生效且 `~/../outside.log` 或白名单外绝对路径请求打开文件
- **THEN** 返回未授权且不产生文件系统副作用
