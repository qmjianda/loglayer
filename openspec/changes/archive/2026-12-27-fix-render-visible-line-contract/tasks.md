# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `visible_window_render_matches_unified_crlf_and_truncation_contract`；初始长行返回 `start=11001` 段（期望空）。

## 2. 实现

- [x] 2.1 新增 `prepare_visible_line_text`（CR 清理/10000 字节截断+标记/Transform），`render_visible_rows` 改用。

## 3. 验证

- [x] 3.1 新测试及既有 visible_window 渲染测试通过。
- [x] 3.2 `cargo test --workspace`（219 passed）、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
