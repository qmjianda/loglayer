# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `workspace_search_exact_limit_is_not_marked_truncated`；初始 `max_results=2` 返回 `truncated=true`（期望 false）。

## 2. 实现

- [x] 2.1 仅在 `total >= max_results` 时遇到下一条匹配才置 `truncated=true`；保留当前文件已收集结果并继续扫描以确认是否有多余匹配。

## 3. 验证

- [x] 3.1 新测试转绿且既有 workspace_search 测试通过。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
