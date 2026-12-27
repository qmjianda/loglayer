# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `whole_word_regex_alternation_matches_longer_branch_with_boundaries`；初始 `foo|foobar` 匹配 `foobar` 返回 false。
- [x] 1.2 渲染/TRANSFORM 断言整词交替分支（HIGHLIGHT 无段、替换未生效）。

## 2. 实现

- [x] 2.1 新增整体整词正则模式与 `compile_whole_word_wrapper`；`LineMatcher` 整词正则走整体正则/解码文本。
- [x] 2.2 `render.rs` 使用整体正则与 `captures_at` 跨度提取；`CompiledTransform` 包装正则、位移数字模板并在手动替换循环中保留边界字符。

## 3. 验证

- [x] 3.1 新断言及既有 whole_word/transform 测试通过。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
