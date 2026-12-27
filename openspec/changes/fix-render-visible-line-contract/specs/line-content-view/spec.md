# Spec Delta

## ADDED Requirements

### Requirement: 核心可见行渲染遵循统一 CRLF 与 10000 字节截断契约

核心 `render_visible_rows` 在计算渲染段前 MUST 与宿主行读取路径一致：移除 `\r`、将行内 `\n` 替换为空格；按 UTF-8 字符边界截断到 10000 字节并在发生截断时追加 `... [truncated]`；随后应用 Transform 图层。由此长行截断后不可见的匹配 MUST NOT 产生超出截断文本范围的段偏移；CRLF 行清洗后 MUST NOT 匹配 `\r`。

#### Scenario: 超长行截断后段不越界

- **WHEN** 行内容为 11000 个 `x` 后跟 ` ERROR\r\n`，HIGHLIGHT 查询 `ERROR`
- **THEN** 截断文本仅含前 10000 字节与截断标记，无 `ERROR`
- **AND** `render_visible_rows` 返回的 `segments` 为空（不得出现 `start=11001` 等越界段）

#### Scenario: CRLF 清洗后不匹配回车

- **WHEN** 行内容为 `alpha\r\n`，HIGHLIGHT 使用 regex `\r`
- **THEN** `render_visible_rows` 返回的 `segments` 为空
