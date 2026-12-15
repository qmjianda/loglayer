# Proposal

## Why

JSON 数值在 Python 与 JavaScript 中的字符串化不一致：`1.0` 在 Python `str()` 为 `"1.0"`，JSON.parse 后却是数字 `1`。当前 `JSON_FIELD` 的 equals 用 `str(value)` 与输入文本逐字比较，前端 `JSON_FIELD_HIGHLIGHT` 用 `String(actual)` 比较，导致：

- `{"v":1.0}` 用 `equals "1"` 过滤不命中（后端）；
- `{"v":1.0}` 用 `equals "1.0"` 高亮不命中（前端）；
- 同一字段在过滤图层与高亮图层结果不一致。

## What Changes

- 后端 `JsonFieldLayer._equals`：实际值为 int/float 时，若输入可解析为有限浮点数则按数值比较；否则不匹配。
- 前端 `equalsValue`：实际值为 number 时，仅当输入符合十进制数字形状时按 `Number` 比较；字符串仍按字符串语义。
- 布尔/null/字符串分支保持不变；补充 `1`/`1.0`/`1e0` 等价、非数字与字符串不误匹配的测试。

## Capabilities

### New Capabilities

- `json-field-equality`: JSON 字段 equals 对数值表示的统一语义（后端过滤与前端高亮一致）。

### Modified Capabilities

（无）

## Impact

- 后端：`backend/loglayer/builtin/json_field.py`
- 前端：`frontend/src/rendering/jsonHighlightRenderer.ts`
- 测试：`tests/unit/test_json_numeric_equality.py`、`frontend/src/rendering/jsonFieldHighlightRenderer.test.ts`
