# Tasks

## 1. 复现（红）

- [x] 1.1 新增核心 `empty_line_anchor_relocates_instead_of_matching_stale_empty_slice`；初始头插后返回 `Exact {6,6}`（期望 `Relocated {13,13}`）。

## 2. 实现

- [x] 2.1 `resolve_anchor` 对空引文锚点调用 `resolve_empty_line_anchor`：Exact 校验前后上下文，按后上下文原始字节搜索候选并用前上下文后缀消歧，歧义/缺失返回 Dangling。
- [x] 2.2 新增宿主端到端 `empty_line_bookmark_relocates_after_head_insert`。

## 3. 验证

- [x] 3.1 新测试转绿且既有 anchor/bookmark 测试通过。
- [x] 3.2 变基最新 main 后 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
