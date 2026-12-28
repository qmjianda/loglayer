# workspace-persistence Delta

## ADDED Requirements

### Requirement: 受管工作区文档叶节点不得跟随符号链接

工作区持久化读写 `.loglayer/workspace.json`、`workspace.bak.json`、损坏隔离文件及其临时文件时，MUST 拒绝跟随受管目录内预置的符号链接：读取与恢复仅接受真实普通文件（符号链接视为缺失，不读取也不复制其外部目标）；写入/隔离 MUST 使用唯一临时文件名并以 `create_new` 方式创建（不得使用可预测固定临时名跟随预置链接），目标为符号链接时仅移除链接本身后原子替换，不得改写链接指向的外部文件。

#### Scenario: 预置临时文件符号链接不覆盖外部文件

- **WHEN** 工作区 `.loglayer/` 为真实目录且存在 `.loglayer/workspace.tmp -> /outside/victim.txt`，调用 `put_workspace_state` 写入状态
- **THEN** 外部 `victim.txt` 内容保持不变
- **AND** 工作区状态正常落盘并可在重启后读取

#### Scenario: 主文档或备份为符号链接

- **WHEN** `.loglayer/workspace.json` 或 `workspace.bak.json` 是指向外部合法工作区文档的符号链接
- **THEN** 读取接口返回空安全默认值，不暴露外部文档中的状态或文件历史
- **AND** 后续写入仅原子替换工作区内的链接本身，不修改外部文件，也不把外部内容轮换为备份

#### Scenario: 损坏隔离临时路径被预置链接

- **WHEN** 主文档截断损坏且 `.loglayer/workspace.corrupt.tmp` 为指向外部文件的符号链接
- **THEN** 损坏隔离原子写不跟随该链接，外部文件保持不变
