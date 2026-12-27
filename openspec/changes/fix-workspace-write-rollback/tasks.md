# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `state::persistence_tests::failed_workspace_persistence_rolls_back_in_memory_document`；初始写入失败后读取得到 `"L"`。

## 2. 实现

- [x] 2.1 `with_workspace` 持久化失败时回滚内存文档快照并返回 `None`。

## 3. 验证

- [x] 3.1 新测试与全部 persistence 测试通过。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
