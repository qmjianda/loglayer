# Tasks

## 1. 复现（红）

- [x] 1.1 `state::persistence_tests::workspace_persistence_rejects_preplanted_symlink_entries`：旧实现预置 `workspace.tmp` 符号链接时外部文件被覆盖；`workspace.json`/`workspace.bak.json` 符号链接被跟随读取/恢复；`workspace.corrupt.tmp` 符号链接覆盖外部文件。
- [x] 1.2 `compressed::tests::preplanted_symlink_cache_entry_is_replaced_not_followed`：旧实现直接复用符号链接缓存条目返回外部文件路径。
- [x] 1.3 `text_validation::tests::converted_metadata_does_not_follow_symlink_record`：旧实现跟随 `<derived>.json` 符号链接返回外部元数据。
- [x] 1.4 共享防线契约 `managed_dir::tests::managed_file_helpers_reject_symlink_entries_and_write_safely`（拒绝非法文件名校验、链接目标只读/替换不触碰外部目标、目录占位拒绝）。

## 2. 实现

- [x] 2.1 `managed_dir` 新增 `read_managed_text` / `write_managed_file_atomic`（唯一隐藏临时文件 + `create_new`，符号链接目标仅移除链接本身）。
- [x] 2.2 `state.rs` 工作区文档读写/备份/损坏隔离统一接入共享防线。
- [x] 2.3 `compressed.rs::prepare_in_dir` 仅复用真实普通文件，预置链接/占位移除后重新解压。
- [x] 2.4 `text_validation.rs::converted_metadata_for` 仅读取真实普通记录文件。
- [x] 2.5 新增宿主端到端看护 `host::tests::open_gzip_replaces_preplanted_symlink_cache_entry`。

## 3. 验证

- [x] 3.1 目标测试转绿；`cargo test --workspace`、`cargo check --workspace`、`perf_gate` 通过。
- [x] 3.2 `openspec-cn validate fix-managed-dir-leaf-symlinks --strict` 通过并归档主规范。
- [ ] 3.3 推送分支、PR CI 与 light E2E 全绿后合并。
