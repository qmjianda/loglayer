# shortcut-discovery

## ADDED Requirements

### Requirement: 输入框内全局命令快捷键

系统 SHALL 允许 `Ctrl/Cmd+Shift+P` 与 `F1` 在输入框聚焦时打开命令面板；普通字符和 `?` 仍按输入处理。

#### Scenario: 搜索框内打开命令面板

- **WHEN** 搜索输入框聚焦且用户按下 `Ctrl/Cmd+Shift+P`
- **THEN** 命令面板打开

#### Scenario: 输入问号

- **WHEN** 输入框聚焦且用户输入 `?`
- **THEN** 输入框正常输入问号，不打开快捷键面板
