# file-open-side-effects Specification

## Purpose
TBD - created by archiving change fix-open-file-invalid-path-side-effects. Update Purpose after archive.

## Requirements

### Requirement: 打开文件失败路径无工作区持久化副作用

`open_file` 在目标不是普通文件、不存在、编码非法或映射打开失败时 SHALL 返回失败；在该失败路径上 MUST NOT 切换当前工作区、创建 `.loglayer` 目录/数据库或清理遗留持久化文件。显式编码非法时 MUST 在任何 gzip 解压缓存写入与目录创建之前失败；仅当文件成功打开且编码解析成功后，才以文件所在目录初始化工作区与缓存或物化有效 gzip 缓存。

#### Scenario: 打开目录

- **WHEN** 调用 `open_file("dir", <directory>)`
- **THEN** 返回 False
- **AND** `_workspace_dir` 保持原值，父目录不创建 `.loglayer`

#### Scenario: 空路径解析为目录

- **WHEN** 在目录 cwd 下以空路径调用 `open_file`
- **THEN** 返回 False 且不产生工作区/缓存副作用

#### Scenario: 非法编码

- **WHEN** 对合法文件以不支持的编码调用 `open_file`
- **THEN** 返回 False 且工作区不被切换、不创建 `.loglayer`

#### Scenario: 合法 gzip 搭配非法编码

- **WHEN** 以不支持的显式编码打开合法 `.log.gz`
- **THEN** 返回 False
- **AND** `_workspace_dir` 保持原值，文件目录不创建 `.loglayer` 或解压缓存文件

### Requirement: 损坏 gzip 打开失败无工作区/缓存副作用

`open_file` 处理 gzip 日志时 SHALL 在解压与编码解析成功后才切换工作区/初始化缓存；损坏或截断的 gzip MUST 返回失败且不切换工作区、不创建 `.loglayer` 目录或数据库。`materialize_gzip` 对损坏 gzip MUST NOT 回退到临时目录重试，并 SHALL 清理本次新建的空缓存目录；合法 gzip 仍按原语义解压到工作区缓存并打开。

#### Scenario: 打开损坏 gzip

- **WHEN** 调用 `open_file("bad-gz", <含非 gzip 内容的 .log.gz>)`
- **THEN** 返回 False
- **AND** `_workspace_dir` 保持原值，文件目录不创建 `.loglayer`

#### Scenario: 合法 gzip 正常打开

- **WHEN** 打开包含两行日志的合法 `.log.gz`
- **THEN** 触发 fileLoaded 且 lineCount 为 2
- **AND** 工作区切换为该文件所在目录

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
