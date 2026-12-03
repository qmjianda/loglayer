# file-tree-navigation

## ADDED Requirements

### Requirement: 工作区根名称规范化

系统 SHALL 在路径带尾斜杠时仍显示目录 basename（如 `audit-ws`），不得回退为完整路径。

#### Scenario: 尾斜杠路径

- **WHEN** 选择 `/tmp/opencode/audit-ws/`
- **THEN** 根节点显示 `audit-ws`

### Requirement: 内部目录过滤

系统 SHALL 在文件树与路径选择器中隐藏内部 `.loglayer` 目录。

#### Scenario: 显示工作区

- **WHEN** 工作区包含 `.loglayer/workspace.db`
- **THEN** 文件树和选择器不显示 `.loglayer`
