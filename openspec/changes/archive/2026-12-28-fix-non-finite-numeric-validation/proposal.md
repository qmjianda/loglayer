# Proposal

## Why

图层数值配置在两个入口对“有效数值”的判定漂移：科学计数法溢出为非有限值（如 `1e999`）或 `inf`/`NaN` 文本在后端与前端、校验与渲染之间结论不一致：

- `JSON_FIELD` 的 `gt`/`lt` 阈值在后端直接 `parse::<f64>()`，`1e999` 被解析为 `Infinity` 且视为激活条件：`gt` 隐藏所有行、`lt` 匹配所有含数值字段的行；而高亮渲染器已拒绝非有限阈值，结构等价配置在过滤与高亮之间结果不一致。
- 前端 `getLayerConfigIssues` 仅用十进制正则校验 `gt`/`lt` 与 `RELATIVE_TIME_FILTER.value`，`1e999`/`1e309` 能通过正则但 `Number()` 为 `Infinity`（后端相对时间配置明确按非法 no-op），因此无警告提示，用户看到“配置合法但过滤/相对时间无效”。

## What Changes

- 后端新增共享 `layers::parse_finite_f64`（trim → parse → `is_finite`），统一用于 JSON 字段数值比较（`gt`/`lt`/数值 `equals`）、相对时间数值解析与渲染器（`JSON_FIELD_HIGHLIGHT`、ROWTINT opacity）。
- `JSON_FIELD` 的非有限阈值与现有“非数值阈值”语义一致：条件不激活、保留所有行；渲染器不产出样式。
- 前端新增共享 `utils/numberText.ts::parseFiniteNumberText`，`layerValidation.ts` 与 `jsonHighlightRenderer.ts` 共用；`1e999`/`1e309`/溢出科学计数法触发“大于/小于需要有效数值”与“时间数值需为正数”提示。
- 新增先红后绿回归：核心 `layers::tests::json_field_numeric_thresholds_reject_non_finite_values`、前端 `layerValidation.test.ts` 溢出用例、`jsonFieldHighlightRenderer.test.ts` 非有限阈值锁定用例、`numberText.test.ts` 共享防线契约。

## Capabilities

### Modified Capabilities

- `layer-config-validation-feedback`：前端校验拒绝解析为无穷大的数值配置。
- `structured-json-logs`：JSON 字段 gt/lt/数值 equals 阈值必须为有限数值，非有限按无效配置 no-op。
- `relative-time-config-safety`：前端校验与后端 no-op 语义一致拒绝溢出非有限数值。

## Impact

- 核心：`crates/loglayer-core/src/{layers,render}.rs` 及单测
- 前端：`frontend/src/utils/{numberText.ts,layerValidation.ts,layerValidation.test.ts,numberText.test.ts}`、`frontend/src/rendering/{jsonHighlightRenderer.ts,jsonFieldHighlightRenderer.test.ts}`
- 无协议/版本/依赖/UI 结构变化
