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

### Requirement: 查找框正则语法校验与后端 Rust 引擎对齐

`EditorFindWidget` 在正则模式下的即时无效校验 MUST 使用与后端 Rust 引擎一致的宽松规则：对 `(?i)error`、`(?P<word>ERROR)` 等 JS `RegExp` 无法编译但后端可执行的构造 MUST NOT 显示“正则无效”或错误态，SHALL 正常显示匹配计数/无结果状态；普通非法表达式（如 `[`）MUST 继续即时显示“正则无效”。

#### Scenario: 后端合法内联标志与命名组

- **WHEN** 查找框 `query="(?i)error"` 或 `query="(?P<word>ERROR)"`、`config.regex=true` 且后端返回 3 条匹配
- **THEN** 不显示“正则无效”，显示 `1 / 3`（或对应当前/总数）

#### Scenario: 普通非法表达式仍即时提示

- **WHEN** 查找框 `query="["`、`config.regex=true`
- **THEN** 显示“正则无效”且不显示“无结果”

### Requirement: 侧栏搜索框正则校验与后端 Rust 引擎对齐

侧栏 `SearchPanel` 在正则模式下 MUST 使用与后端 Rust 引擎一致的宽松校验：`(?i)ERROR`、`(?P<word>ERROR)` 等 JS `RegExp` 无法编译但后端可执行的构造 MUST NOT 显示“无效的正则表达式”；普通非法表达式（如 `[`）MUST 继续显示无效提示。

#### Scenario: 后端合法构造不误报

- **WHEN** 侧栏搜索框 `externalQuery="(?i)ERROR"` 或 `"(?P<word>ERROR)"` 且 `config.regex=true`
- **THEN** 不渲染“无效的正则表达式”提示

#### Scenario: 普通非法正则仍提示

- **WHEN** 侧栏搜索框 `externalQuery="["` 且 `config.regex=true`
- **THEN** 显示“无效的正则表达式”
