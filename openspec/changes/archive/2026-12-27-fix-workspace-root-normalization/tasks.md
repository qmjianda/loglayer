# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `workspace_root_normalizes_dot_segments_for_single_cache_and_document`；初始经 root 读取 alias 写入的 `b` 返回 `""`。

## 2. 实现

- [x] 2.1 新增 `normalize_absolute_path` 并在 workspace_root_for_read/for、set_workspace_dir、Session target_workspace 应用。

## 3. 验证

- [x] 3.1 新测试转绿且既有持久化测试通过。
- [x] 3.2 `cargo test --workspace`（214 passed）、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
