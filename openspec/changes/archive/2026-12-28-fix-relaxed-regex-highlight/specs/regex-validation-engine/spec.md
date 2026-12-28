## MODIFIED Requirements

### Requirement: 按执行引擎校验正则

前端配置校验 SHALL 在 JS `RegExp` 校验前通过共享宽松语法转换层将后端 Rust 合法且可等价转换的构造转换为 JS 语法：起始全局内联标志（`(?i)`/`(?-i)`/`(?m)`/`(?s)`）合并进 JS flags，命名捕获组 `(?P<name>...)` 转为 JS `(?<name>...)`。FILTER、TRANSFORM、TIME_RANGE、JSON_FIELD 与浏览器本地渲染层 HIGHLIGHT、ROWTINT、JSON_FIELD_HIGHLIGHT 对上述可等价转换的宽松语法 MUST NOT 再提示“正则表达式无效”；后端合法但 JS 无法等价表示的标志语法（`x/U/u/R`、作用域标志）在后端执行层保持宽松不误报，本地渲染层仍按 JS 严格校验。转换后仍非法的表达式（如 `(?i)[`）与普通非法表达式（如 `[`）MUST 继续提示“正则表达式无效”。

#### Scenario: 后端图层合法语法

- **WHEN** FILTER 配置 `query="(?P<word>ERROR)"` 且 regex=true
- **THEN** 不返回“正则表达式无效”

#### Scenario: 前端图层同语法

- **WHEN** HIGHLIGHT 配置 `query="(?P<word>ERROR)"` 或 `query="(?i)ERROR"` 且 regex=true
- **THEN** 不返回“正则表达式无效”

#### Scenario: 宽松前缀掩盖的非法表达式

- **WHEN** FILTER 或 HIGHLIGHT 配置 regex=true、表达式为 `(?i)[`
- **THEN** 仍返回“正则表达式无效”

#### Scenario: 普通非法表达式

- **WHEN** FILTER 或 JSON_FIELD 配置 regex=true、表达式为 `[`
- **THEN** 仍返回“正则表达式无效”

## ADDED Requirements

### Requirement: 宽松正则在浏览器本地高亮路径按等价语义执行

搜索高亮（`LogRow` 行内搜索片段、`HighlightedText` 结果行）、本地渲染回退（`registry.buildMatcher`）、规则引擎（`ruleEngine`）与 `JSON_FIELD_HIGHLIGHT` 在构造 JS `RegExp` 时 MUST 复用共享 `utils/regexCompat.ts::translateRustRegex`：起始全局内联标志 `(?i)`/`(?m)`/`(?s)` 与 `(?-i)` 等 MUST 改写为等价 JS flags（覆盖或关闭配置默认大小写策略），`(?P<name>...)` MUST 转换为 JS `(?<name>...)`，并与 `wholeWord` 包裹、`ROWTINT` 匹配及有界 matcher 缓存组合生效。无法等价表示或真正非法的模式 MUST 按既有错误隔离降级为 no-op，不得抛错中断其他高亮或整行渲染。

#### Scenario: 内联标志覆盖大小写敏感配置

- **WHEN** 搜索或 HIGHLIGHT regex=true、caseSensitive=true、query="(?i)ERROR"、文本为 `error ERROR`
- **THEN** 本地高亮产生覆盖 `error` 与 `ERROR` 两处的片段

#### Scenario: 关闭默认大小写不敏感

- **WHEN** HIGHLIGHT regex=true、默认 caseSensitive=false、query="(?-i)ERROR"、文本为 `error ERROR`
- **THEN** 本地高亮仅覆盖大写的 `ERROR`

#### Scenario: 命名捕获组本地高亮

- **WHEN** 搜索或 HIGHLIGHT regex=true、query="(?P<word>ERROR)"、文本为 `xx ERROR yy`
- **THEN** 本地高亮精确覆盖区间 `[3,8)`

#### Scenario: 搜索结果行高亮

- **WHEN** 后端以宽松正则返回匹配行、结果面板渲染 `HighlightedText`
- **THEN** 结果行内匹配片段仍以高亮 span 呈现而非整行纯文本

#### Scenario: 非法或不可等价模式隔离降级

- **WHEN** query="(?i)[" regex=true，或使用 JS 无法等价表示的作用域/扩展标志
- **THEN** 本地高亮返回空片段降级，不抛错且不影响其余图层与行文本渲染
