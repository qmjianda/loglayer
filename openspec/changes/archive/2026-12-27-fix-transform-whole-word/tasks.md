# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `layers::tests::transform_whole_word_uses_unicode_word_boundaries_for_punctuation_and_cjk`；初始失败：`.log` 整词对 `a .log file` 不替换（`a X file` 期望）。

## 2. 实现

- [x] 2.1 `search::word_boundary_ok` 统一前后非词字符判断；`render.rs` 复用。
- [x] 2.2 `CompiledTransform` 移除 `\b` 包裹，改为 `whole_word` 标志 + `replace_all` 闭包边界过滤 + `Captures::expand` 模板展开。

## 3. 验证

- [x] 3.1 新测试覆盖标点首尾、词内不替换、CJK/全角、捕获组引用并通过。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
