# Tasks

## 1. 复现（红）

- [x] 1.1 `layers::tests::json_field_numeric_thresholds_reject_non_finite_values`：`gt/lt` 阈值 `1e999`/`inf`/`-inf`/`NaN` 旧代码隐藏/误匹配行先红。
- [x] 1.2 `layerValidation.test.ts`：JSON gt/lt 与 RELATIVE_TIME_FILTER 的 `1e999` 旧代码无提示先红。
- [x] 1.3 `jsonFieldHighlightRenderer.test.ts` / `numberText.test.ts`：锁定高亮与共享解析防线。

## 2. 实现

- [x] 2.1 后端新增共享 `parse_finite_f64`，接入 `layers.rs` 与 `render.rs` 全部 f64 配置解析入口。
- [x] 2.2 前端新增共享 `parseFiniteNumberText`，接入 `layerValidation.ts` 与 `jsonHighlightRenderer.ts`。
- [x] 2.3 更新 OpenSpec 主规范并归档。

## 3. 验证

- [x] 3.1 目标测试转绿；`cargo test --workspace`、`cargo check --workspace`、`perf_gate` 通过。
- [x] 3.2 前端 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build`、`npm test` 全绿。
- [x] 3.3 `openspec-cn validate fix-non-finite-numeric-validation --strict` 通过并归档；PR CI 与 light E2E 全绿后合并。
