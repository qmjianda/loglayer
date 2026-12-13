# app-orchestration-structure Delta

## ADDED Requirements

### Requirement: 重新打开的 fileLoaded 不得被关闭守卫丢弃

系统 SHALL 区分“已关闭文件的迟到信号”与“正在重新打开的文件”。当文件正在打开（已调用后端 `openFile`）时，即使 React 尚未提交 `wasOpen=true`，到达的 `fileLoaded` MUST 被接受并合并。

#### Scenario: 重新打开关闭文件

- **WHEN** 文件当前 `wasOpen === false`
- **AND** 用户触发重新打开，`openFile` 已发起
- **AND** `fileLoaded` 在 `wasOpen=true` 提交前到达
- **THEN** 文件元数据被更新
- **AND** bridged count 被写入
- **AND** 文件成为激活文件

#### Scenario: 新建文件的状态提交前收到信号

- **WHEN** `addNewFiles` 已把新文件加入列表并调用 `openFile`
- **AND** `fileLoaded` 在列表状态提交前到达
- **THEN** 文件被接受，不因“未知非 CLI 文件”被忽略
- **AND** 不产生重复条目

#### Scenario: 显式关闭后的迟到信号仍被忽略

- **WHEN** 文件已关闭且没有新的打开请求
- **AND** 收到该文件的迟到 `fileLoaded`
- **THEN** 文件列表与 bridged count 保持不变
- **AND** 不把该文件设为激活文件
