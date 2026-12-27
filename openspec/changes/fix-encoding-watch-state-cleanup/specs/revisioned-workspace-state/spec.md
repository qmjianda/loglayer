# revisioned-workspace-state Delta

## MODIFIED Requirements

### Requirement: 编码切换请求可取消且取消后不得提交

`SetFileEncoding` 任务 MUST 使用请求自身的取消令牌（而不是另建不可被 RPC 取消的令牌）；RPC `Cancel`、连接关闭或新请求取代时 MUST 取消该任务；任务完成前/actor 提交前若令牌已取消 MUST 返回 `Cancelled` 且保持会话编码、源版本、索引与渲染结果不变，不得发出 `FileLoaded` 或提交新编码。编码任务失败、取消、被取代或源版本栅栏过期时，若其 `job_seq` 仍为当前请求，MUST 释放会话 `active_cancel` 令牌；被编码任务抢占且在途监视任务已取消的 `updating` 监视状态 MUST 恢复为 `ready`、递增 `revision/sequence` 并广播 `FileWatchUpdated`。编码任务成功提交新源版本前 MUST 递增 `watch_job_seq` 并取消/清理 `watch_cancel` 使旧源在途监视刷新失效；若此前监视状态为 `updating`，提交 MUST 广播 `ready` 状态事件。计划/搜索/过滤任务失败、取消或源版本栅栏拒绝时，若其 `job_seq` 仍为当前请求，MUST 释放 `active_cancel` 且不得误清后续新任务的令牌。

#### Scenario: 取消进行中的编码切换

- **WHEN** 对已打开 UTF-8 文件发起 `set_file_encoding` 切换到 GBK，请求进入 dispatch 后发送 RPC `Cancel`
- **THEN** 请求返回 `Cancelled` 分类
- **AND** 会话编码保持 `utf-8`、未提交新源版本
- **AND** 会话 `active_cancel` 被清理，被抢占的 `updating` 监视状态恢复 `ready` 并广播事件

#### Scenario: 新编码请求取代旧请求

- **WHEN** 旧编码切换任务尚有在途计算时发起新的编码切换
- **THEN** 旧任务令牌被取消且其迟到 CommitEncoding 被拒绝，仅最新请求按栅栏提交

#### Scenario: 编码失败或搜索失败清理任务状态

- **WHEN** `set_file_encoding` 因未知编码失败，或 `search` 因非法正则失败
- **THEN** 请求返回错误分类
- **AND** 会话不残留 `active_cancel` 令牌，监视状态不停留在 `updating`

#### Scenario: 编码切换成功失效旧源监视并广播 ready

- **WHEN** 监视刷新处于 `updating` 时发起并成功完成编码切换
- **THEN** 在途旧监视任务令牌被取消并失效
- **AND** 会话发布 `FileWatchUpdated { state: ready }` 且 GET_FILE_INFO 显示 `ready`
