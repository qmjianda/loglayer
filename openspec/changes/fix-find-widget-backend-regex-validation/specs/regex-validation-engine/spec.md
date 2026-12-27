# Spec Delta

## ADDED Requirements

### Requirement: 查找框正则语法校验与后端 Rust 引擎对齐

`EditorFindWidget` 在正则模式下的即时无效校验 MUST 使用与后端 Rust 引擎一致的宽松规则：对 `(?i)error`、`(?P<word>ERROR)` 等 JS `RegExp` 无法编译但后端可执行的构造 MUST NOT 显示“正则无效”或错误态，SHALL 正常显示匹配计数/无结果状态；普通非法表达式（如 `[`）MUST 继续即时显示“正则无效”。

#### Scenario: 后端合法内联标志与命名组

- **WHEN** 查找框 `query="(?i)error"` 或 `query="(?P<word>ERROR)"`、`config.regex=true` 且后端返回 3 条匹配
- **THEN** 不显示“正则无效”，显示 `1 / 3`（或对应当前/总数）

#### Scenario: 普通非法表达式仍即时提示

- **WHEN** 查找框 `query="["`、`config.regex=true`
- **THEN** 显示“正则无效”且不显示“无结果”
