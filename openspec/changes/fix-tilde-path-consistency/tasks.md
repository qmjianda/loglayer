# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `host::tests::tilde_paths_are_expanded_consistently_across_rpc_commands`；初始失败：`OpenFile("~/logs/app.log")` 返回 `file not found: ~/logs/app.log`。

## 2. 实现

- [x] 2.1 统一 `access::expand_tilde`（`~`/`~/`/`~\`，`HOME`/`USERPROFILE`），`main.rs` 重导出并删除重复实现。
- [x] 2.2 `AppState::workspace_root_for{,_read}` 展开 `folder_path`。
- [x] 2.3 `host.rs` 新增 `resolve_allowed_path`/`resolve_allowed_folder`，并接入 OpenFile/ExportLogs/SearchWorkspace/目录/检查/转换/工作区命令与 Ready。

## 3. 验证

- [x] 3.1 新测试与 `access::tests::tilde_expansion_handles_root_and_both_separators` 转绿。
- [ ] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
