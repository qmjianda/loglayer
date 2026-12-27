# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `watch_detects_same_size_inplace_rewrite_with_restored_mtime`；初始 `change="unchanged"`（期望 `"rewrite"`）且内容仍 `alpha`。

## 2. 实现

- [x] 2.1 `WatchMeta`/`WatchSnapshot`/`Session` 增加 `ctime_ns`；`read_meta` 在 Unix 计算 ctime 纳秒，`Session::open_with_progress` 改用 `read_meta` 初始化元数据。
- [x] 2.2 快速路径、栅栏与 `try_commit_refresh` 均比较 ctime。

## 3. 验证

- [x] 3.1 新测试转绿，既有 watch 测试通过。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过（变基后复跑）。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
