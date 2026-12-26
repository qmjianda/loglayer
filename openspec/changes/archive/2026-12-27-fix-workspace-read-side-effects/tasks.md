# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `state::persistence_tests::workspace_read_apis_do_not_create_or_rewrite_persistence`；初始失败：读缺失工作区后创建 `.loglayer/workspace.json` 并切换 `workspace_dir`；已有文档读取会写备份/重写。

## 2. 实现

- [x] 2.1 新增 `workspace_root_for_read`（不改当前 `workspace_dir`）。
- [x] 2.2 `get_workspace_state`/`get_workspace_files`/`load_workspace_config` 改用 `read_workspace_doc`，避免 `persist_doc` 写盘与备份轮换；写接口保持不变。

## 3. 验证

- [x] 3.1 新测试与既有工作区持久化/损坏恢复测试转绿。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
