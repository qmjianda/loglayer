# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `host::tests::read_visible_lines_and_search_range_clamp_oversized_requests`；初始失败：12,000 行文件 `count=1_000_000` 返回 12,000 行（期望限制 2,000）。

## 2. 实现

- [x] 2.1 新增 `MAX_VISIBLE_LINE_WINDOW=2_000`、`MAX_SEARCH_MATCHES_RANGE=10_000` 常量并钳制 `ReadVisibleLines`/`GetSearchMatchesRange`；`start_rank` 使用 `usize::try_from`。
- [x] 2.2 测试覆盖超大/正常可见窗口、超大搜索范围与首项正确性。

## 3. 验证

- [x] 3.1 新测试与既有宿主/RPC 测试转绿。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
