# revisioned-workspace-state Delta

## MODIFIED Requirements

### Requirement: 编码切换请求可取消且取消后不得提交

`SetFileEncoding` 任务 MUST 使用请求自身的取消令牌（而不是另建不可被 RPC 取消的令牌）；RPC `Cancel`、连接关闭或新请求取代时 MUST 取消该任务；任务完成前/actor 提交前若令牌已取消 MUST 返回 `Cancelled` 且保持会话编码、源版本、索引与渲染结果不变，不得发出 `FileLoaded` 或提交新编码。失败、取消或栅栏拒绝后 MUST 按当前 `job_seq` 释放 `active_cancel`，并恢复被抢占的监视 `updating` 状态；提交新源版本前 MUST 失效旧源在途监视任务。

#### Scenario: 取消进行中的编码切换

- **WHEN** 对已打开 UTF-8 文件发起 `set_file_encoding` 切换到 GBK，请求进入 dispatch 后发送 RPC `Cancel`
- **THEN** 请求返回 `Cancelled` 分类
- **AND** 会话编码保持 `utf-8`、未提交新源版本
- **AND** 会话 `active_cancel` 被清理，被抢占的 `updating` 监视状态恢复 `ready` 并广播事件

#### Scenario: 新编码请求取代旧请求

- **WHEN** 旧编码切换任务尚有在途计算时发起新的编码切换
- **THEN** 旧任务令牌被取消且其迟到 CommitEncoding 被拒绝，仅最新请求按栅栏提交

#### Scenario: 编码切换成功失效旧源监视并广播 ready

- **WHEN** 监视刷新处于 `updating` 时发起并成功完成编码切换
- **THEN** 在途旧监视任务令牌被取消并失效
- **AND** 会话发布 `FileWatchUpdated { state: ready }` 且 GET_FILE_INFO 显示 `ready`

### Requirement: 会话异步任务失败或取消按任务序号释放状态

计划/搜索/过滤任务与监视刷新在失败、取消、被取代或栅栏拒绝时，MUST 仅在任务序号仍等于当前会话序号时清理 `active_cancel`/`watch_cancel`，不得误清后续新任务令牌；仍属当前任务的监视刷新失败或被栅栏拒绝时 MUST 恢复 `ready`、递增 `revision/sequence` 并广播 `FileWatchUpdated`，不得覆盖新任务状态。

#### Scenario: 编码或计划任务失败清理令牌

- **WHEN** `set_file_encoding` 因未知编码失败，或 `search` 因非法正则失败
- **THEN** 请求返回错误分类
- **AND** 会话不残留 `active_cancel` 令牌，被抢占的监视状态不停留在 `updating`

#### Scenario: 监视刷新被视图栅栏拒绝恢复 ready

- **WHEN** 监视刷新在途期间 `ApplyView` 推进 `job_seq` 使 `CommitWatch` 栅栏拒绝
- **THEN** 会话恢复 `WatchState::Ready`、清理 `watch_cancel` 并广播 `FileWatchUpdated`
- **AND** 未提交的刷新结果不改写当前源内容
