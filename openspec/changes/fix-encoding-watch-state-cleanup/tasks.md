# Tasks

## 1. 复现（红）

- [x] 1.1 `host::tests::failed_encoding_switch_settles_watch_state_and_job_token`：失败的编码切换残留 `active_cancel` 与 `updating` 且无 ready 事件。
- [x] 1.2 `host::tests::successful_encoding_switch_publishes_watch_ready_after_preempting_refresh`：成功编码切换未广播 `FileWatchUpdated` ready。
- [x] 1.3 `host::tests::watch_commit_rejected_by_view_fence_restores_ready_and_clears_cancel`：视图栅栏拒绝后 `updating` 滞留、`watch_cancel` 残留。
- [x] 1.4 `host::tests::stale_watch_commit_cannot_override_unavailable_state`：不可访问后迟到监视提交可改回 `ready` 并覆盖源。
- [x] 1.5 `host::tests::failed_search_clears_active_cancel_token`：失败搜索残留 `active_cancel`。
- [x] 1.6 扩展 `cancel_during_encoding_switch_does_not_commit` 断言取消后清理令牌并恢复 `ready`。
- [x] 1.7 运行目标测试确认全部先红失败。

## 2. 实现

- [x] 2.1 新增 `settle_aborted_encoding_job` 与 `release_active_cancel_if_current` 共享清理函数。
- [x] 2.2 `SetFileEncoding` 失败/取消/源版本栅栏路径接入清理；`CommitEncoding` 提交时失效在途监视任务并在 `updating -> ready` 广播事件。
- [x] 2.3 `spawn_plan_job` 错误路径与 `CommitPlan` 取消/源版本栅栏路径释放当前 `active_cancel`。
- [x] 2.4 `CommitWatch` 栅栏拒绝复用恢复函数；`restore_watch_ready_after_failure` 清理 `watch_cancel`。
- [x] 2.5 `unavailable` 分支与快速路径恢复失效在途监视任务。

## 3. 验证

- [x] 3.1 目标测试转绿；全量 `cargo test --workspace`、`cargo check --workspace`、`perf_gate` 通过。
- [x] 3.2 `openspec-cn validate fix-encoding-watch-state-cleanup --strict` 通过并归档主规范。
- [x] 3.3 推送分支、PR CI + light E2E 全绿后合并。
