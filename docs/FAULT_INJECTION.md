# 故障注入与确定性回放清单（任务 5.3）

所有用例为确定性（固定 fixture/固定顺序/可重放）；Rust 测试统一通过 `cargo test --workspace` 运行。

| 故障域 | 场景 | 确定性回归用例 |
| --- | --- | --- |
| 迟到/乱序/取消 | 连续视图请求乱序、取消后不提交 | `host::tests::concurrent_view_requests_discard_superseded_result`、`rpc::tests::ws_cancel_long_request_and_invalid_frame_errors`、`search::tests::progress_callback_and_mid_scan_cancellation`、`useSearch.test.ts`、`useBookmarks.test.tsx`、`usePluginWidgets.test.ts` |
| 快速切换文件/工作区 | 工作区切换丢弃迟到 open、关闭立即重开 | `host::tests::workspace_switch_discards_late_open_commit`、`host::tests::immediate_reopen_after_close_discards_old_plan_result`、`host::tests::rapid_close_reopen_cycles_leave_no_stale_sessions`、`rpc::tests::ws_revision_conflict_and_stale_view_rejected`、`useWorkspaceConfig.restore.test.ts` |
| 追加/截断/替换/轮转 | 增量目录与计划对拍、watch fence 旧任务丢弃 | `watch::tests::*`、`source::tests::extend_matches_full_rebuild_across_appends`、`plan::tests::incremental_append_*`、`host::tests::bookmark_anchors_relocate_survive_append_and_mark_dangling_on_replace`、`test_file_watch_tail.py` |
| 损坏 gzip | 打开失败无残留临时文件、资源计数回落 | `host::tests::corrupt_gzip_open_fails_without_residual_resources`、`compressed::tests::*` |
| 损坏工作区 | 截断 JSON/部分坏条目/未来 schema 隔离与备份回退 | `state::persistence_tests::truncated_json_falls_back_to_backup_and_quarantines_corrupt_raw`、`partial_corruption_isolates_bad_entries_and_repairs_document`、`future_schema_version_is_quarantined_and_falls_back_to_safe_default`、`test_persistence_resilience.py` |
| 并发保存 | 多线程并发 put 后文档完整可重启读取 | `state::persistence_tests::concurrent_saves_remain_serialized_and_document_stays_parseable` |
| 断线重连 | 重连先订阅快照、事件序号过滤、重复事件丢弃 | `bridge_client.reconnect.test.ts`、`workspaceProjection.test.ts`、`rpc::tests::ws_reconnect_snapshot_and_monotonic_sequence`、`test_reconnect_recovery.py` |
| 事件乱序/积压 | sequence/revision 过滤、Lagged 快照重同步 | `workspaceProjection.test.ts`、`rpc::tests::ws_reconnect_snapshot_and_monotonic_sequence` |
| 编码/空文件/边界 | 编码切换/GBK/UTF-16/空文件/读取边界 | `source::tests::*`、`encoding::*`、`tests/parity_harness.rs::encoding_parity_*`、`host::tests::source_versions_track_*` |

无外部数据库/CRDT/认证依赖；固定种子由确定性 fixture 生成（无随机时钟依赖），重放同一 `cargo test` 命令得到相同结果。
