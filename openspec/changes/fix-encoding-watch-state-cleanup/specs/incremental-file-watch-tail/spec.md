# incremental-file-watch-tail Delta

## MODIFIED Requirements

### Requirement: 监视刷新期间发布 updating 状态

当 `CheckFileWatch` 判定文件已变化并启动实际刷新（截断/替换/追加/重写）时，宿主 MUST 在开始计算前将会话监视状态置为 `updating`、递增 `session.revision/sequence` 并广播携带该状态的 `FileWatchUpdated` 事件（`GetFileInfo`/诊断同步可见），不中断已有内容视图。刷新成功提交 MUST 发布 `ready`（revision/sequence 继续递增）；失败、取消或被栅栏拒绝（如视图任务推进 `job_seq` 或编码切换提交新源版本）时，若该任务仍为当前监视任务 MUST 恢复 `ready`、清理 `watch_cancel` 并广播，被新任务取代时不得覆盖新任务状态。监视转为 `unavailable` 或快速路径恢复 `ready` 时 MUST 递增 `watch_job_seq` 并取消/清理 `watch_cancel`，使旧源在途刷新失效，迟到提交不得把 `unavailable` 覆盖为 `ready` 或改写已有行内容。

#### Scenario: 追加刷新事件顺序

- **WHEN** 已打开文件追加内容后调用 `CheckFileWatch`
- **THEN** 响应前的事件流依次包含 `state=updating` 与 `state=ready` 的 `FileWatchUpdated`
- **AND** 两条事件的 revision/sequence 严格递增
- **AND** 响应与随后 `GetFileInfo` 显示 `state=ready` 及新行数

#### Scenario: 取消或失败不永久停留在 updating

- **WHEN** 监视刷新因 RPC 取消/IO 失败/视图栅栏拒绝未提交且未被新任务取代
- **THEN** 会话恢复 `state=ready`、清理 `watch_cancel` 并广播一次更新事件

#### Scenario: 不可访问后迟到刷新不得覆盖状态

- **WHEN** 监视刷新在途期间文件被删除并调用 `CheckFileWatch` 进入 `unavailable`
- **THEN** 在途监视任务被取消并失效
- **AND** 旧任务的迟到提交被拒绝，响应与 `GetFileInfo` 保持 `unavailable` 且源内容不被覆盖
