# Spec Delta

## MODIFIED Requirements

### Requirement: 空视图状态

系统 SHALL 在文件已加载但为空、或被过滤为 0 行时显示明确的“没有可见的日志行”，不得永久显示加载中提示；加载中 SHALL 显示中文“正在加载日志行...”。切换文件时 SHALL 清除上一文件的行号指示。

#### Scenario: 空文件

- **WHEN** 打开 0 行文件
- **THEN** 显示空视图提示而不是加载中提示

#### Scenario: 过滤后无可见行

- **WHEN** 图层过滤后 totalLines 为 0
- **THEN** 显示无可见行提示

#### Scenario: 切换文件行号

- **WHEN** 从 300 行文件切到空文件
- **THEN** 状态栏不显示上一文件的行号

#### Scenario: 非空文件加载中

- **WHEN** 非空文件仍在加载且视口尚未测量
- **THEN** 显示“正在加载日志行...”
