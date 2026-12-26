# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `host::tests::close_while_open_in_flight_cancels_and_does_not_commit`；初始失败：`CloseFile` 返回 `ok: false`（且打开任务提交文件）。

## 2. 实现

- [x] 2.1 `AppState.pending_opens` + `register_pending_open`/`clear_pending_open`，同 `file_id` 新打开取消旧打开。
- [x] 2.2 `OpenFile` 取消检查覆盖 `cancel`/`open_cancel`，取消/错误路径清理 pending 并释放压缩临时资源。
- [x] 2.3 `CloseFile` 取消 pending open 并返回成功；`CommitOpen` 按 `open_request_id` 验证 pending 记录，迟到/被取代提交清理会话并拒绝。

## 3. 验证

- [x] 3.1 新测试转绿；既有 `intermediate_state_is_invisible_until_open_commits`、`workspace_switch_discards_late_open_commit`、`close_during_processing_does_not_pollute_reopened_session` 保持通过。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
