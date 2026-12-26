# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `host::tests::watch_unavailable_state_persists_until_file_recovers`；初始失败：`GetFileInfo` 的 `watch.state` 在 `CheckFileWatch` 返回 unavailable 后仍为 `Ready`。

## 2. 实现

- [x] 2.1 `Session` 增加 `watch_state` 字段（压缩文件初始 Unavailable/普通 Ready），`watch_status` 与诊断快照使用该字段。
- [x] 2.2 `spawn_watch_job` 读取失败栅栏下持久化 Unavailable；元数据未变提前分支恢复 Ready；`try_commit_refresh`/`CommitEncoding` 同步重置状态。

## 3. 验证

- [x] 3.1 新测试（删除→unavailable 持久化→重建→ready 且 3 行）转绿。
- [ ] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
