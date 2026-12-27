## ADDED Requirements

### Requirement: gzip 解压受管目录不得跟随符号链接逃逸

`materialize_gzip` 在工作区缓存路径 `.loglayer/decompressed` 被符号链接或普通文件占用、或经共享防线判定不可用时 MUST 不跟随符号链接写入工作区外部，而回退到按用户隔离的安全临时目录（`<temp>/loglayer-<scope>/decompressed`）完成解压；回退目录经共享防线校验（非符号链接、私有权限、可写），校验失败 MUST 返回错误且不写入目标位置。

#### Scenario: 工作区 `.loglayer` 为符号链接时安全回退

- **WHEN** 工作区 `.loglayer` 是指向外部目录的符号链接并打开其中的 `.gz` 日志
- **THEN** 解压缓存写入安全临时回退目录而非符号链接目标
- **AND** 外部目标目录不产生任何解压文件
- **AND** 会话可正常读取解压内容

#### Scenario: 回退临时目录为符号链接被拒绝

- **WHEN** 系统临时目录下用户作用域路径被预置为指向外部目录的符号链接且工作区缓存不可用
- **THEN** `materialize_gzip` 返回错误且不向外部目录写入解压文件
