# Spec Delta

## ADDED Requirements

### Requirement: 打开中的文件可被关闭或重开取消

当 `OpenFile` 任务尚在准备/索引（未提交会话）时，对同一 `file_id` 的 `CloseFile` MUST 被接受（`Ack.ok=true`），取消该打开任务的取消令牌，并保证任务完成后不提交会话、不发出 `FileLoaded` 事件，且从待打开记录中清理；对同一 `file_id` 的新 `OpenFile` MUST 取消旧任务，旧任务完成时不得覆盖新任务或污染会话，仅最新且仍有效的打开可提交。

#### Scenario: 索引期间关闭文件

- **WHEN** 对 50 万行日志发起 `OpenFile` 后立即对同一 `file_id` 发送 `CloseFile`
- **THEN** `CloseFile` 返回 `Ack { ok: true }`
- **AND** `OpenFile` 返回取消/错误结果且文件不出现在打开文件快照中

#### Scenario: 旧任务迟到提交被拒绝

- **WHEN** 已取消（关闭/被新打开取代/工作区切换）的旧打开任务完成并发送提交
- **THEN** actor 不创建或覆盖该文件会话并释放旧会话资源
- **AND** 待打开记录在成功、失败或取消后均被清理
