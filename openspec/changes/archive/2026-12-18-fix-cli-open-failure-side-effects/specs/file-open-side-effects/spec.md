# Spec Delta

## ADDED Requirements

### Requirement: CLI 文件路径打开失败无工作区副作用

CLI 路径应用层 `apply_cli_paths` 处理文件路径时 SHALL 委托 `open_file` 完成映射与编码解析，MUST NOT 在打开前预切换工作区或创建 `.loglayer`。文件打开失败（如损坏 gzip、编码非法或路径消失）MUST 返回 `{"kind":"file","ok":false}` 且不切换工作区、不创建 `.loglayer`/缓存数据库；打开成功且当前无工作区时 SHALL 以文件所在目录初始化工作区，已有工作区时 SHALL 保留当前工作区；目录路径仍显式切换工作区并广播 `workspaceOpened`。

#### Scenario: CLI 打开损坏 gzip 失败

- **WHEN** 对损坏 `.log.gz` 调用 `apply_cli_paths([path])` 且当前无工作区
- **THEN** 返回结果 `kind` 为 `file`、`ok` 为 False
- **AND** `_workspace_dir` 保持 None，不创建 `.loglayer`，无会话残留

#### Scenario: CLI 打开合法文件初始化工作区

- **WHEN** 当前无工作区时对合法日志文件调用 `apply_cli_paths([path])`
- **THEN** 打开成功并建立会话
- **AND** `_workspace_dir` 为该文件所在目录

#### Scenario: 已有工作区不被文件路径切换

- **WHEN** 当前工作区为 `/ws` 时对另一目录的合法日志文件调用 `apply_cli_paths([path])`
- **THEN** 打开成功且 `_workspace_dir` 保持 `/ws`
