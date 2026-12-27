## ADDED Requirements

### Requirement: 工作区持久化目录不得越界读写

工作区持久化读写 `.loglayer/workspace.json` 及其备份/损坏隔离文件前 MUST 校验 `.loglayer` 为真实目录而非符号链接；为符号链接或普通文件占位时读取 MUST 返回安全默认值、写入 MUST 返回失败并保持既有内存文档回滚语义，不得读取或写入工作区外部路径。

#### Scenario: `.loglayer` 为符号链接时写入失败且外部无文件

- **WHEN** 工作区目录下 `.loglayer` 是指向外部目录的符号链接，调用 `put_workspace_state` 等写入接口
- **THEN** 写入返回失败
- **AND** 外部目标目录不产生 `workspace.json`/备份/临时文件
- **AND** 内存文档回滚，后续读取返回默认值

#### Scenario: `.loglayer` 为符号链接时读取不读取外部文档

- **WHEN** 工作区 `.loglayer` 为指向外部目录的符号链接且外部目录存在 `workspace.json`
- **THEN** `get_workspace_state`/`get_workspace_files`/`load_workspace_config` 不读取该外部文档，返回空安全默认值
