# log-viewer-rendering

## ADDED Requirements

### Requirement: 空视图状态

系统 SHALL 在文件已加载但为空、或被过滤为 0 行时显示明确的“没有可见的日志行”，不得永久显示“Loading lines...”；切换文件时 SHALL 清除上一文件的行号指示。

#### Scenario: 空文件

- **WHEN** 打开 0 行文件
- **THEN** 显示空视图提示而不是 Loading

#### Scenario: 过滤后无可见行

- **WHEN** 图层过滤后 totalLines 为 0
- **THEN** 显示无可见行提示

#### Scenario: 切换文件行号

- **WHEN** 从 300 行文件切到空文件
- **THEN** 状态栏不显示上一文件的行号

### Requirement: 自动换行安全行为

系统 SHALL 在虚拟滚动支持可变行高前禁用自动换行生效，避免行内容重叠；设置项 SHALL 明确提示当前不可用。

#### Scenario: 开启自动换行

- **WHEN** 用户查看自动换行设置
- **THEN** 控件不可启用并说明虚拟滚动暂不支持

#### Scenario: 行不重叠

- **WHEN** 查看任意文件
- **THEN** 相邻日志行不因换行内容互相覆盖
