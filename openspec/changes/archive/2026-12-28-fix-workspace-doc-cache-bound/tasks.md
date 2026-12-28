# Tasks

## 1. 复现（红）

- [x] 1.1 `state::persistence_tests::workspace_doc_cache_is_lru_bounded_and_reloads_evicted_roots`：连续写入 36 个不同工作区根，旧实现缓存条目增长到 36 且断言 `<= 32` 失败先红。
- [x] 1.2 `state::persistence_tests::workspace_doc_cache_bounds_read_only_roots`：只读加载 35 个不同工作区根，旧实现缓存条目增长到 35 且断言先红。

## 2. 实现

- [x] 2.1 `state.rs` 新增 `MAX_CACHED_WORKSPACES = 32` 与有界 LRU `WorkspaceCache`（命中刷新最近使用顺序、超限淘汰队首最旧根）。
- [x] 2.2 `with_workspace` 与 `read_workspace_doc` 统一经 `get_or_load` 访问缓存，移除两处直接 `entry(...).or_insert_with` 的无界插入。

## 3. 验证

- [x] 3.1 目标测试先红（2 failed）后绿（2 passed）。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate` 通过。
- [x] 3.3 `openspec-cn validate fix-workspace-doc-cache-bound --strict` 通过并归档主规范。
- [x] 3.4 推送分支、PR CI 与 light E2E 全绿后合并。
