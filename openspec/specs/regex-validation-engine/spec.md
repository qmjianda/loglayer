# regex-validation-engine Specification

## Purpose

图层配置校验按正则实际执行引擎区分策略：后端执行的 FILTER/TRANSFORM/TIME_RANGE/JSON_FIELD 遇到 `(?i)`、`(?P<name>...)` 等非 JS 构造时不误报；浏览器执行的 HIGHLIGHT/ROWTINT/JSON_FIELD_HIGHLIGHT 仍按 JS 严格校验，普通非法表达式继续提示。

## Requirements

### Requirement: 按执行引擎校验正则

前端配置校验 SHALL 区分正则执行引擎：FILTER、TRANSFORM、TIME_RANGE、JSON_FIELD 由后端执行，遇到 `(?i)` 等内联标志或 `(?P<name>...)` 等非 JS 构造时 MUST NOT 仅因 JS `RegExp` 无法编译而提示“正则表达式无效”；HIGHLIGHT、ROWTINT、JSON_FIELD_HIGHLIGHT 在浏览器执行，MUST 继续使用 JS 校验。普通非法表达式 MUST 继续提示。

#### Scenario: 后端图层合法语法

- **WHEN** FILTER 配置 `query="(?P<word>ERROR)"` 且 regex=true
- **THEN** 不返回“正则表达式无效”

#### Scenario: 前端图层同语法

- **WHEN** HIGHLIGHT 配置 `query="(?P<word>ERROR)"` 且 regex=true
- **THEN** 返回“正则表达式无效”（浏览器 JS 无法编译）

#### Scenario: 普通非法表达式

- **WHEN** FILTER 或 JSON_FIELD 配置 regex=true、表达式为 `[`
- **THEN** 仍返回“正则表达式无效”
