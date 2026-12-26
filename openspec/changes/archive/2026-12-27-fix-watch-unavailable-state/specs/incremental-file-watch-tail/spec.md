# Spec Delta

## ADDED Requirements

### Requirement: 监视不可访问状态持久化并自动恢复

对普通文件监视调用 `CheckFileWatch` 且路径暂时不存在/不可读取时，宿主 MUST 把会话监视状态持久化为 `unavailable`，使随后 `GetFileInfo`、`FileSnapshot.watch`、诊断快照等读取到相同状态，且不丢失已有行内容；当文件恢复可读后，下一次成功检查或刷新 MUST 将状态恢复为 `ready` 并更新内容（即使恢复后的文件元数据与原基线相同）。状态更新 MUST 受文件实例/源版本栅栏保护，不覆盖已关闭或已切换版本的会话。

#### Scenario: 文件删除后快照保留 unavailable

- **WHEN** 已打开文件被删除后调用 `CheckFileWatch`
- **THEN** 响应状态为 `unavailable`
- **AND** 随后的 `GetFileInfo` 中 `watch.state` 仍为 `unavailable`

#### Scenario: 文件恢复后回到 ready

- **WHEN** 同一路径被重新创建并可读后再次调用 `CheckFileWatch`
- **THEN** 响应与 `GetFileInfo` 中 `watch.state` 恢复为 `ready`
- **AND** 行数/内容更新为恢复后的文件版本
