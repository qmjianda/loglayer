# Design

- **根因**：数值文本校验分散为“十进制正则 + parse::<f64>/Number()”，未统一检查解析结果的有限性；JS 与 Rust 对溢出科学计数法都会得到 ±Infinity，但两者在不同入口分别放行或拒绝，导致过滤、高亮、前端提示三方语义漂移。
- **共享防线**：
  - Rust `loglayer_core::layers::parse_finite_f64(&str) -> Option<f64>`：trim 后解析并过滤非有限值；`layers.rs`（JSON_FIELD 编译/数值 equals、RELATIVE_TIME_FILTER）与 `render.rs`（JSON_FIELD_HIGHLIGHT、数值 equals、ROWTINT opacity）统一调用，全仓仅保留此一处 `parse::<f64>`。
  - 前端 `utils/numberText.ts::parseFiniteNumberText(raw)`：十进制正则 + `Number.isFinite`；`layerValidation.ts` 与 `jsonHighlightRenderer.ts` 共用，避免校验与渲染再次分叉。
- **语义**：非有限阈值与既有“非数值阈值”一致——JSON_FIELD 不激活（全部行保留）、该字段高亮不生效、前端显示可读提示；相对时间后端已 no-op，前端补齐提示。
- **兼容**：合法有限数值（十进制/小数/科学计数法如 `1e2`、`-1e2`、`12.5`）行为不变；错误文案复用既有常量。
- **验证**：先红核心 1 条（旧代码 `gt 1e999` 返回 `[]` 隐藏全部行）+ 前端 layerValidation 2 条失败；修复后目标测试、全量 Rust/前端门禁、perf_gate 通过。
