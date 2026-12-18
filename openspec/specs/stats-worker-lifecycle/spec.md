# stats-worker-lifecycle Specification

## Purpose
TBD - created by archiving change fix-stats-worker-lifecycle. Update Purpose after archive.

## Requirements

### Requirement: 装饰层同步退役旧统计 Worker

`sync_decorations` 在更新渲染层后 SHALL 退役（stop/disconnect/回收）既有 `stats` worker，再按需启动新的统计 worker；MUST NOT 让旧 worker 继续运行或在新统计之后发出过期 `statsFinished`。`_start_pipeline` 退役 pipeline/stats worker 时 SHALL 从 `session.workers` 移除引用。

#### Scenario: 连续修饰层同步

- **WHEN** 用户连续多次修改高亮等渲染层配置触发 `sync_decorations`
- **THEN** 每次新同步前旧 `StatsWorker` 被取消/退役
- **AND** `session.workers["stats"]` 指向新 worker，不累积运行中的旧 worker

#### Scenario: 移除全部查询渲染层

- **WHEN** 用户删除最后一个带查询的渲染层并同步
- **THEN** 旧统计 worker 被退役，不再产生过期统计信号

#### Scenario: 非法 payload 原子性保持

- **WHEN** `sync_decorations` 收到非法 payload
- **THEN** 返回 False 且既有 worker 与图层状态保持不变

### Requirement: 渲染层同步与关闭会话串行化

`sync_decorations` SHALL 在会话读锁（`session.read_lock`）内完成活跃会话校验、渲染层实例构建、会话状态提交、旧统计 worker 退役、刷新信号发射及新统计 worker 启动。并发 `close_file` MUST 等待进行中的 `sync_decorations` 临界区结束；会话已关闭或不再是当前会话时 `sync_decorations` MUST 返回 False 且不得启动新 worker 或发射关闭后的统计信号。

#### Scenario: 同步期间关闭被阻塞

- **WHEN** `sync_decorations` 已进入同步临界区并暂停在刷新信号发射处，另一线程调用 `close_file`
- **THEN** `close_file` 必须等待 `sync_decorations` 释放会话读锁后才能完成
- **AND** `sync_decorations` 返回成功且随后会话被关闭并从 `_sessions` 移除

#### Scenario: 已关闭会话拒绝装饰层同步

- **WHEN** 会话已关闭或已从 `_sessions` 替换/移除
- **THEN** `sync_decorations` 返回 False
- **AND** 不修改图层状态、不启动 `StatsWorker`、不发射统计信号
