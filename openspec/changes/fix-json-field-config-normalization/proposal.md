# Proposal

## Why

`JSON_FIELD` 过滤与 `JSON_FIELD_HIGHLIGHT` 高亮/既有 Python 实现对配置空白处理不一致：

1. **字段路径未 trim**：旧实现 `JsonFieldLayer` 对 `field` 执行 `str(raw_field).strip()`，前端高亮渲染器 `render_json_field_highlight` 也 `trim()`；Rust `layers.rs::compile_condition` 直接使用原始 `field`，`field=" level "` 无法解析字段 `level`，`field="   "` 还会被当作已填写字段（active=true）从而隐藏全部行，而非按未激活图层保留全部行。
2. **数值 equals 输入未 trim**：`render.rs::equals_json_value` 与旧 Python `float(self.value)` 接受带首尾空白的数值文本（`" 1 "`）；Rust `layers.rs::json_field_matches` 使用 `target.parse::<f64>()` 未 trim，导致 `value=" 1 "` 时高亮命中但过滤不命中，违反 `json-field-equality`「过滤与高亮使用相同语义」。

先红：新增 `layers::tests::json_field_config_normalizes_field_and_numeric_values`，初始失败：带空白字段过滤返回空可见集（期望 `[0]`）。

## What Changes

- `layers.rs::compile_condition` 的 `JSON_FIELD` 分支对 `field` 做 `.trim()` 后再判定 active 与解析路径（纯空白字段按未激活处理）。
- `layers.rs::json_field_matches` 数值 `equals` 对输入值 `target.trim().parse::<f64>()`，与高亮渲染及 gt/lt 一致。
- 新增核心回归测试覆盖带空白字段、纯空白字段、带空白数值 equals 及高亮一致性。

## Capabilities

### Modified Capabilities

- `json-field-path-resolution`：JSON 字段路径配置首尾空白在过滤/高亮解析前统一 trim，纯空白视为空路径。
- `json-field-equality`：JSON 数值 equals 的输入空白处理在过滤与高亮中一致。

## Impact

- 核心：`crates/loglayer-core/src/layers.rs`
- 协议/前端无变化、不改版本号。
