# Spec Delta

## MODIFIED Requirements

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
