# Tasks

## 1. 复现（红）

- [x] 1.1 新增宿主 `workspace_search_invalid_regex_reports_readable_error`；初始消息为英文 `regex parse error`。

## 2. 实现

- [x] 2.1 `search_workspace_impl` 将 `CoreError::InvalidPattern` 映射为 `搜索表达式无效: {detail}` 的 `InvalidInput` 错误。

## 3. 验证

- [x] 3.1 新测试转绿且既有工作区搜索测试通过。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
