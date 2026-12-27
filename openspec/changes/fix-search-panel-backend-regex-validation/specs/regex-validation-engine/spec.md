# Spec Delta

## ADDED Requirements

### Requirement: 侧栏搜索框正则校验与后端 Rust 引擎对齐

侧栏 `SearchPanel` 在正则模式下 MUST 使用与后端 Rust 引擎一致的宽松校验：`(?i)ERROR`、`(?P<word>ERROR)` 等 JS `RegExp` 无法编译但后端可执行的构造 MUST NOT 显示“无效的正则表达式”；普通非法表达式（如 `[`）MUST 继续显示无效提示。

#### Scenario: 后端合法构造不误报

- **WHEN** 侧栏搜索框 `externalQuery="(?i)ERROR"` 或 `"(?P<word>ERROR)"` 且 `config.regex=true`
- **THEN** 不渲染“无效的正则表达式”提示

#### Scenario: 普通非法正则仍提示

- **WHEN** 侧栏搜索框 `externalQuery="["` 且 `config.regex=true`
- **THEN** 显示“无效的正则表达式”
