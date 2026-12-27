# Tasks

## 1. 复现（红）

- [x] 1.1 `host::tests::workspace_search_zero_max_results_returns_empty_and_truncated`：旧实现 `max_results=0` 返回 1 条先红。
- [x] 1.2 `host::tests::workspace_search_file_scan_cap_marks_truncated`：旧实现超过 2000 文件时 `truncated=false` 先红。
- [x] 1.3 `WorkspaceSearchPanel.test.tsx`：零结果 `truncated=true` 时旧组件无「部分文件未搜索」提示先红。
- [x] 1.4 `walk_workspace_files_reports_truncation_only_when_extra_file_exists`：目录遍历辅助函数契约（恰好上限不截断、超出报告截断）。

## 2. 实现

- [x] 2.1 `walk_workspace_files` 返回截断布尔值，`search_workspace_impl` 接入并定义文件/结果上限常量。
- [x] 2.2 `max_results` 支持 0 语义（`min` 封顶不再下限钳到 1）。
- [x] 2.3 前端零结果 `truncated` 分支显示结果不完整提示。

## 3. 验证

- [x] 3.1 目标测试转绿；`cargo test --workspace`、`cargo check --workspace`、`perf_gate` 通过。
- [x] 3.2 前端 `tsc/lint/format:check/protocol:check/build` 与相关 Vitest 通过。
- [x] 3.3 `openspec-cn validate fix-workspace-search-bounds --strict` 通过并归档主规范。
- [x] 3.4 推送分支、PR CI 与 light E2E 全绿后合并。
