# Spec Delta

## ADDED Requirements

### Requirement: 工作区搜索覆盖 gzip 日志的解压内容

`search_workspace` MUST 对根目录下的 `.gz` 日志先解压到受管缓存（优先工作区 `.loglayer/decompressed/`，不可写时回退受管临时目录），再按解压后的文本行进行匹配：返回的文件分组 MUST 使用原始 `.gz` 路径与文件名，`line` 为解压文本的 1-based 行号，`content` 为解压文本命中行；损坏或无法解压的 `.gz` MUST 被跳过而不使整个搜索失败。

#### Scenario: 命中 gzip 日志解压内容

- **WHEN** 工作区根目录含 `app.log.gz`，解压后第 2 行为 `needle in gzip log`，用户搜索 `needle`
- **THEN** 结果恰好包含 1 条命中，文件路径以 `app.log.gz` 结尾、名称为 `app.log.gz`
- **AND** 命中行号为 2 且行内容包含 `needle in gzip log`

#### Scenario: 损坏的 gzip 不影响其他文件

- **WHEN** 目录同时含损坏的 `.gz` 与包含查询词的普通 `.log`
- **THEN** 损坏 `.gz` 被跳过，普通 `.log` 的命中仍正常返回

#### Scenario: 白名单内符号链接不泄漏外部内容

- **WHEN** 配置 allowed-root 为工作区目录，目录内存在指向白名单外日志文件或目录的符号链接
- **THEN** 工作区搜索与递归日志列表不读取/不展开白名单外的文件内容与目录项
