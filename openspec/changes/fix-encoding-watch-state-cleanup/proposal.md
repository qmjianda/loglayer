# Proposal

## Why

宿主会话的异步任务（编码切换、搜索/过滤计划、文件监视刷新）在失败、取消、被新请求取代或栅栏拒绝时，缺少统一的「按任务序号校验所有权后释放会话状态」防线：

- `SetFileEncoding` 启动时会取消在途监视刷新并递增 `watch_job_seq`，但任务失败/取消/栅栏过期时未清理 `active_cancel`，也未恢复被抢占而滞留在 `updating` 的监视状态，且不广播 `FileWatchUpdated`。
- `SetFileEncoding` 成功提交时未失效新启动的在途监视任务，也未在 `updating -> ready` 时广播监视状态事件。
- `ApplyView`/`Search` 计划任务失败或取消时残留 `active_cancel` 令牌；`CommitPlan` 因源版本变化被栅栏拒绝时同样残留。
- `CommitWatch` 因视图任务推进 `job_seq` 被栅栏拒绝时停留在 `updating` 且残留 `watch_cancel`；监视转为 `unavailable` 时未失效在途刷新任务，迟到结果可把已不可访问的文件改回 `ready` 并覆盖旧内容。

以上导致会话任务状态泄漏、监视状态与真实状态不一致，违反 `incremental-file-watch-tail` 与 `revisioned-workspace-state` 的状态收敛与过期结果丢弃要求。

## What Changes

- 新增共享防线 `settle_aborted_encoding_job`：编码任务失败/取消/栅栏过期且仍属当前 `job_seq` 时清理 `active_cancel`，并恢复无监视令牌持有的 `updating` 孤儿状态、递增 `revision/sequence` 并广播 `FileWatchUpdated`。
- 新增 `release_active_cancel_if_current`：计划/搜索/过滤任务失败、取消或源版本栅栏拒绝时仅清理仍属于当前请求的 `active_cancel`，不误清后续任务令牌。
- `CommitEncoding` 成功提交时递增 `watch_job_seq`、取消并清理 `watch_cancel` 以失效在途旧源刷新；若此前为 `updating` 则广播 `ready`。
- `restore_watch_ready_after_failure` 恢复 `ready` 时同步清理 `watch_cancel`，并在 `CommitWatch` 栅栏拒绝路径复用，保证 `updating` 不会滞留。
- 监视转为 `unavailable` 或快速路径恢复 `ready` 时失效在途监视任务（递增 `watch_job_seq`、取消并清理 `watch_cancel`），拒绝迟到结果覆盖。
- 新增先红宿主回归测试覆盖失败/取消编码切换、成功编码切换、视图栅栏拒绝、计划任务失败、不可访问后迟到监视提交五类路径。

## Capabilities

### Modified Capabilities

- `revisioned-workspace-state`：扩展编码切换取消与计划任务生命周期要求，明确失败/取消/栅栏过期时按任务序号释放取消令牌。
- `incremental-file-watch-tail`：扩展监视刷新/不可访问状态要求，明确栅栏拒绝、编码抢占与不可访问转换均需收敛 `updating` 状态并失效过期任务。

## Impact

- 宿主：`crates/loglayer-local/src/host.rs`
- 协议/前端/版本号无变化
