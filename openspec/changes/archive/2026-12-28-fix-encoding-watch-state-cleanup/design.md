# Design

- **任务所有权栅栏**：`job_seq`/`watch_job_seq` 同时用于成功提交与失败清理。清理函数只能在对应序号仍等于当前会话序号时释放状态，避免旧任务误清新任务持有的 `active_cancel`/`watch_cancel`。
- **孤儿 updating 判定**：`SetFileEncoding` 启动时取消并取走 `watch_cancel`，但保留 `watch_state=updating` 直到任务结束；因此 `updating && watch_cancel.is_none()` 表示被编码任务抢占且无监视任务持有的孤儿状态，失败/取消时恢复 `ready`。
- **状态事件一致**：状态从 `updating` 恢复/提交为 `ready` 时递增 `session.revision/sequence` 并广播 `FileWatchUpdated`，与既有监视状态事件规范一致。
- **过期监视结果失效**：转为 `unavailable`、快速路径恢复 `ready`、编码提交新源版本时均递增 `watch_job_seq` 并取消/清理 `watch_cancel`，使在途旧快照的 `CommitWatch` 栅栏必然拒绝；栅栏拒绝后若任务仍属当前监视任务则通过统一恢复函数收敛 `ready`。
- **共享函数**：`settle_aborted_encoding_job`、`release_active_cancel_if_current` 与复用的 `restore_watch_ready_after_failure` 集中在 host 模块，编码/计划/监视入口共用，避免复制清理逻辑。
