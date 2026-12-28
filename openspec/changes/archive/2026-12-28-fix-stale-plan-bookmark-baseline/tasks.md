# Tasks

## 1. 复现（红）

- [x] 1.1 `host::tests::plan_view_decorations_and_bookmarks_reject_stale_source_before_watch_refresh`：旧实现在同大小原地改写后 `ApplyView` 返回 `Ack { ok: true }` 先红；覆盖搜索、装饰层、书签读取/最近书签/写入/评论拒绝与刷新恢复/书签未污染断言。
- [x] 1.2 `host::tests::plan_commands_allow_safe_append_before_watch_refresh`：锁定纯追加旧前缀一致时计划/装饰/书签仍可服务旧快照。

## 2. 实现

- [x] 2.1 `spawn_plan_job` 入口接入 `ensure_source_baseline_for_read`（共享覆盖 `ApplyView`/`Search`，不触碰 `job_seq`/`active_cancel`/缓存）。
- [x] 2.2 `CommitPlan` 提交前基线栅栏：陈旧时清 `active_cancel`、丢弃计划与缓存写入并回 `stale`。
- [x] 2.3 `SetDecorations`、`ToggleBookmark`、`UpdateBookmarkComment` 变更前栅栏；`GetBookmarks`、`GetNearestBookmarkIndex`、`GetNearestBookmarkPhysical` 解析锚点前栅栏。
- [x] 2.4 `spawn_stats_job` 启动与发布前基线栅栏，禁止发布陈旧混合统计。

## 3. 验证

- [x] 3.1 目标测试先红后绿；`cargo test --workspace`、`cargo check --workspace`、`perf_gate` 通过。
- [x] 3.2 `openspec-cn validate fix-stale-plan-bookmark-baseline --strict` 通过并归档主规范。
- [x] 3.3 推送分支、PR CI 与 light E2E 全绿后合并。
