# cross-platform-path-identity Specification

## Purpose
TBD - created by archiving change fix-cross-platform-path-identity. Update Purpose after archive.

## Requirements

### Requirement: 前端路径身份比较遵循运行平台语义

前端对文件路径做身份比较（打开去重、文件树激活/已打开标记、工作区搜索结果定位、待跳转路径匹配）MUST 按运行平台选择语义：Windows 下大小写不敏感且 `/` 与 `\` 等价；Unix 下大小写敏感且反斜杠是合法文件名字符，MUST NOT 转为路径分隔符。

#### Scenario: Unix 仅大小写不同的路径不是同一文件

- **WHEN** Unix 上已打开 `/tmp/App.log`，用户再打开 `/tmp/app.log`
- **THEN** 前端判定为不同文件并新建第二个文件面板
- **AND** 文件树仅为路径精确匹配的条目显示激活/已打开标记

#### Scenario: Unix 反斜杠文件名字符不与目录分隔符混淆

- **WHEN** Unix 上已打开 `/tmp/a\b.log`，用户请求打开 `/tmp/a/b.log`
- **THEN** 前端判定为不同文件，不激活 `/tmp/a\b.log`

#### Scenario: Windows 路径大小写与分隔符归一

- **WHEN** Windows 上已打开 `C:\Logs\App.log`，传入 `c:/logs/app.log`
- **THEN** 前端判定为同一文件并复用已有面板
- **AND** 工作区绝对路径判定识别盘符与 UNC 路径

### Requirement: 工作区相对路径按平台语义存储与还原

宿主存储工作区文件历史、相对路径、书签/锚点键时，Unix MUST 保留文件路径中的字面反斜杠，仅 Windows 将分隔符归一为 `/`；前端还原工作区配置相对路径时 MUST 同样按平台语义处理，Unix 不得把字面反斜杠改写为目录分隔符。

#### Scenario: Unix 含字面反斜杠文件的历史与书签键保持独立

- **WHEN** Unix 工作区同时存在 `a\b.log` 与 `a/b.log`
- **THEN** 宿主为两者保存的相对路径与书签/锚点键互不相同
- **AND** 前端恢复相对路径 `logs/a\b.log` 时得到 `/workspace/logs/a\b.log`

#### Scenario: Windows 相对路径存储统一正斜杠

- **WHEN** Windows 宿主将 `C:\ws\logs\a.log` 存入工作区
- **THEN** 存储相对路径为 `logs/a.log`
- **AND** 前端还原 Windows 相对路径时把 `\` 归一为 `/`
