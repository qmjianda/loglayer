# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `host::tests::watch_detects_replacement_with_same_size_and_mtime`；初始失败：替换后行内容仍为 `"alpha"`（期望 `"bravo"`）。

## 2. 实现

- [x] 2.1 `spawn_watch_job` 未变化快速路径增加 `meta.dev == snapshot.file_dev && meta.ino == snapshot.file_ino`。

## 3. 验证

- [x] 3.1 新测试转绿；既有监视检查/追加/替换/不可用状态测试通过。
- [ ] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
