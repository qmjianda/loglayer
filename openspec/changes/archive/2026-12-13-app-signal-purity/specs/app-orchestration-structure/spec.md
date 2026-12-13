# app-orchestration-structure Delta

## ADDED Requirements

### Requirement: fileLoaded 信号处理保持纯状态更新

系统 SHALL 将 `fileLoaded` 信号引发的文件列表变更实现为纯状态更新；模块级缓存写入、激活文件、书签缓存失效等副作用 MUST 在状态更新器之外执行，且每个被接受的信号只执行一次。

#### Scenario: StrictMode 双调用不重复副作用

- **WHEN** React StrictMode 重放 `setFiles` 的状态更新器
- **THEN** 文件列表只产生一次预期变更
- **AND** bridged count 写入、文件激活、书签缓存失效不因更新器重放而重复执行

#### Scenario: 关闭文件的迟到信号被忽略

- **WHEN** 文件已关闭（`wasOpen === false`）后收到该文件的 `fileLoaded` 信号
- **THEN** 文件列表保持不变
- **AND** 不写入该文件的 bridged count
- **AND** 不把该文件设为激活文件

#### Scenario: CLI 文件不在列表时仍可加入

- **WHEN** `fileId` 以 `cli-` 开头且不在当前文件列表
- **THEN** 文件被加入列表
- **AND** 该文件成为激活文件
- **AND** bridged count 被写入

#### Scenario: 已有打开文件更新元数据

- **WHEN** `fileLoaded` 对应一个已打开（`wasOpen !== false`）的文件
- **THEN** 该文件的 `lineCount`、`rawCount`、`size` 与 `path` 被更新
- **AND** 文件列表顺序保持不变
