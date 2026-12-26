# Spec Delta

## ADDED Requirements

### Requirement: 转换操作表有界裁剪

`ConversionService` MUST 限制已结束（succeeded/failed/cancelled）操作记录的保留数量（上限 64）；新增操作后若超出上限 MUST 按操作序号淘汰最旧的非活动记录，同时保留所有 `queued`/`running` 活动操作与最新记录；操作表大小 MUST 不随累计转换次数无界增长。

#### Scenario: 大量已完成操作后新增转换

- **WHEN** 服务内已有 80 条已完成记录和 1 条 queued 活动记录，再提交 1 个新转换
- **THEN** 操作记录总数不超过 64
- **AND** queued/running 活动记录仍保留（可按 operationId 查询）
- **AND** 最新的已完成记录保留、最旧的已完成记录被淘汰

### Requirement: 受管转换目录陈旧残留清理

解析受管转换输出目录（源目录 `.loglayer/converted` 或回退目录）时 MUST 清理 mtime 早于 1 小时的 `.tmp-*` 临时文件、超龄且缺少 `.json` 记录的孤立派生文件、超龄且缺少对应派生文件的孤立记录文件；未超龄的活动临时文件与成对存在的派生文件/记录 MUST 保留。进程启动时清理回退目录 MUST 保持立即清理全部 `.tmp-*` 与孤立产物的语义。

#### Scenario: 清理陈旧临时与孤立产物

- **WHEN** 受管目录含 2 小时前的 `.tmp-stale.log`、刚写入的 `.tmp-fresh.log`、2 小时前无记录派生文件、2 小时前成对派生/记录文件与 2 小时前孤立记录文件
- **THEN** 陈旧临时文件、孤立派生文件、孤立记录文件被删除
- **AND** 新鲜临时文件与成对派生/记录文件保留

#### Scenario: 工作区转换目录在解析输出目录时被清理

- **WHEN** 源目录 `.loglayer/converted` 中存在 2 小时前的 `.tmp-*`，再次调用 `resolve_conversion_output_dir`
- **THEN** 该目录被选为受管输出目录
- **AND** 超龄临时文件被清理
