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
