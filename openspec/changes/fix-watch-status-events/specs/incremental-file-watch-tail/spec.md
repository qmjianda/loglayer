# Spec Delta

## ADDED Requirements

### Requirement: 监视状态变化事件与状态一致

文件监视状态（`ready`/`unavailable`）发生实际变化时，宿主 MUST 在响应前广播一条携带新状态的 `FileWatchUpdated` 事件，事件中的 `file_id`、`session_id`、`revision` 与 `sequence` 必须反映变更后的会话状态；状态未变化（重复的不可访问检查、已 `ready` 的快速路径检查、过期快照检查） MUST NOT 广播重复事件，只返回当前状态。经由未变化快速路径从 `unavailable` 恢复为 `ready` 同样属于状态变化，MUST 广播事件。

#### Scenario: 连续不可访问只广播一次

- **WHEN** 已打开文件被移走后连续调用两次 `CheckFileWatch`
- **THEN** 首次调用广播一条 `state=unavailable` 的 `FileWatchUpdated`
- **AND** 第二次调用（状态未变）不再广播事件，仍返回 `unavailable`

#### Scenario: 元数据未变快速路径恢复广播事件

- **WHEN** 文件以原 inode/size/mtime 移回并可读后调用 `CheckFileWatch`
- **THEN** 响应与 `GetFileInfo` 显示 `state=ready`
- **AND** 广播恰好一条 `state=ready` 的 `FileWatchUpdated`，其 revision/sequence 大于此前 unavailable 事件
