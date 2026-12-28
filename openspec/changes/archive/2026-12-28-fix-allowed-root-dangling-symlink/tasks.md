# Tasks

## 1. 复现（红）

- [x] 1.1 `access::tests::allowed_roots_reject_dangling_symlink_escapes`：旧实现悬空文件/目录链接逃逸与链接环均被放行先红。
- [x] 1.2 `host::tests::export_logs_rejects_dangling_symlink_escape_outside_allowed_root`：旧实现 `ExportLogs` 返回成功并在白名单外创建目标先红。

## 2. 实现

- [x] 2.1 `access.rs` 新增共享 `resolve_access_path` / `canonicalize_existing_prefix`，白名单根目录与 `path_allowed` 统一复用；链接环 fail-closed。
- [x] 2.2 更新 OpenSpec `local-access-security` 主规范并归档。

## 3. 验证

- [x] 3.1 目标测试转绿；`cargo test --workspace`、`cargo check --workspace`、`perf_gate` 通过。
- [x] 3.2 `openspec-cn validate fix-allowed-root-dangling-symlink --strict` 通过并归档。
- [ ] 3.3 PR CI（Rust ubuntu/windows、前端、coverage、Docker、light E2E）全绿后合并。
