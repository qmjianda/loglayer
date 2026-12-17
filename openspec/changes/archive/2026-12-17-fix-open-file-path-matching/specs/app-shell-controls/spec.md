# Spec Delta

## ADDED Requirements

### Requirement: 打开文件按路径精确去重

按路径打开文件时，系统 SHALL 仅把规范化后绝对路径完全相同的已打开文件视为同一文件；相同 basename 不同目录或仅路径后缀重叠的绝对路径 MUST 打开为独立文件而非激活错误面板。对历史遗留的非绝对路径条目（如 CLI 裸文件名）可保留 basename 兼容匹配。

#### Scenario: 同名不同目录独立打开

- **WHEN** 已打开 `/tmp/a/app.log`，用户通过工作区搜索/最近文件打开 `/tmp/b/app.log`
- **THEN** 新增并激活 `/tmp/b/app.log` 对应文件
- **AND** 不切换到 `/tmp/a/app.log`

#### Scenario: 路径后缀重叠不误匹配

- **WHEN** 已打开 `/other/logs/app.log`，用户打开 `/logs/app.log`
- **THEN** 作为新文件打开，不把 `/other/logs/app.log` 当作同一文件

#### Scenario: 相同绝对路径去重

- **WHEN** 已打开 `/logs/app.log`，用户再次打开规范化后相同的绝对路径
- **THEN** 激活已有文件、不新增重复条目

#### Scenario: 遗留裸文件名兼容

- **WHEN** 已打开文件条目路径为非绝对的 `app.log`，用户打开 `/logs/app.log`
- **THEN** 按遗留兼容规则命中该条目并激活
