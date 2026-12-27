# Tasks

## 1. 复现（红）

- [x] 1.1 `text_validation::tests::fallback_conversion_dir_rejects_symlinked_temp_scope`：旧代码跟随符号链接返回 `Ok` 并创建外部 `converted` 失败。
- [x] 1.2 `compressed::tests::fallback_decompressed_dir_rejects_symlinked_temp_scope` 与 `workspace_loglayer_symlink_does_not_escape_but_uses_safe_fallback`：旧代码写入外部目标/符号链接目标失败。
- [x] 1.3 `state::persistence_tests::workspace_persistence_rejects_symlinked_loglayer_dir`：旧代码写入/读取符号链接指向的外部 `workspace.json` 失败。
- [x] 1.4 运行目标测试确认全部先红失败。

## 2. 实现

- [x] 2.1 核心新增共享 `managed_dir` 模块（逐级拒绝符号链接、私有目录权限校验/收紧、可写探测、用户作用域净化），补边界单测。
- [x] 2.2 `compressed::materialize_gzip` 工作区受管目录接入共享防线，不可用/逃逸时回退按用户隔离安全临时目录。
- [x] 2.3 `text_validation` 转换受管目录/回退目录/启动清理接入共享防线，移除绕过校验的 `create_dir_all` 与路径注入。
- [x] 2.4 `state.rs` 工作区持久化读写经共享防线校验 `.loglayer`，失败保持回滚。
- [x] 2.5 更新 `docs/INVALID_LOG_FILE_CONVERSION.md` 文档说明。

## 3. 验证

- [x] 3.1 目标测试转绿；`cargo test --workspace`、`cargo check --workspace`、`perf_gate` 通过。
- [x] 3.2 `openspec-cn validate fix-secure-managed-temp-dirs --strict` 通过并归档主规范。
- [x] 3.3 推送分支、PR CI 与 light E2E 全绿后合并。
