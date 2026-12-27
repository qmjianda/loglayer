# incremental-file-watch-tail Delta

## MODIFIED Requirements

### Requirement: 监视未变化快速路径校验 ctime 检测同 mtime 原地改写

`CheckFileWatch` 未变化快速路径与前缀/刷新栅栏 MUST 在 `size`、`mtime`、文件身份（dev/ino 或 Windows creation_time）之外同时比较文件状态变更时间 `ctime`（Unix 纳秒）；监视处于 `ready` 时任一字段不同 MUST NOT 返回 `unchanged` 缓存内容，必须进入刷新流程。文件从 `unavailable` 恢复且 size/mtime/身份与原基线一致时，MAY 仅在共享内容采样指纹仍与快照一致时沿用快速恢复路径返回 `ready` 并同步新的 `ctime` 基线（避免 rename 改 ctime 触发无谓重建）；内容指纹不一致 MUST NOT 走快速恢复，必须进入刷新流程并反映新内容。下一次正常监视的 ctime 变化仍须刷新。同 inode 原地改写为不同内容且保持相同大小、恢复相同 mtime 时，`ctime` 变化 MUST 被判定为 `rewrite` 并重建源/计划，使读取内容反映新字节；追加/截断/替换及元数据完全未变文件的既有行为保持不变。

#### Scenario: 同大小同 mtime 原地改写

- **WHEN** 打开 `alpha\n`（6 字节）并建立监视基线后，同 inode 原地改写为同大小 `bravo\n` 且恢复原 mtime
- **THEN** `CheckFileWatch` 完成刷新后 `change` 为 `rewrite`
- **AND** 读取内容为 `bravo`

#### Scenario: 元数据完全未变

- **WHEN** 文件 size、mtime、ctime 与身份均未变化
- **THEN** 快速路径返回 `unchanged` 且不重建源/计划；`unavailable` 状态可恢复为 `ready`

#### Scenario: unavailable 期间同大小同 mtime 改写后恢复

- **WHEN** 文件不可访问进入 `unavailable` 后，同 inode 被改写为同大小不同内容并恢复原 mtime，再移回原路径
- **THEN** `CheckFileWatch` 不返回 `unchanged`/旧内容，而是按 `rewrite` 刷新源与计划并恢复 `ready`
- **AND** 后续读取返回改写后的新内容
