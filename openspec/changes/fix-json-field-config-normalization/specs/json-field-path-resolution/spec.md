# Spec Delta

## ADDED Requirements

### Requirement: JSON 字段过滤配置的字段路径首尾空白归一

`JSON_FIELD` 过滤图层在解析字段路径与判断配置是否激活前 MUST 对 `field` 执行首尾空白 trim，与 `JSON_FIELD_HIGHLIGHT` 及旧实现一致；纯空白字段 MUST 视为空路径（图层未激活、全部行保持可见），带空白的合法路径 MUST 按 trim 后路径解析命中。

#### Scenario: 带空白字段路径仍命中

- **WHEN** JSON 行 `{"level":"INFO"}` 使用 `field=" level "`、`operator="equals"`、`value="INFO"`
- **THEN** 过滤命中该行

#### Scenario: 纯空白字段视为未激活

- **WHEN** `field="   "` 且其它运算符/值字段任意
- **THEN** 图层不隐藏任何行（所有行保持可见）
