# Spec Delta

## ADDED Requirements

### Requirement: 恢复书签时非字符串注释归一为空字符串并保留条目

工作区恢复书签时，对非负整数键的条目 MUST 保留该行标记：注释值为字符串时 MUST 原样保留；注释值为非字符串（`null`、数字、布尔、对象、数组等）时 MUST 归一为空字符串，MUST NOT 因注释类型非法而丢弃整条书签。负键/非整数键仍 MUST 被过滤。

#### Scenario: 非字符串注释归一且字符串保留

- **WHEN** 工作区文档存储 `bookmarks.app.log` 为 `{"0":null,"1":"keep","2":42}` 并打开 3 行日志文件
- **THEN** `GetBookmarks` 返回 3 条书签：第 0、2 行注释为空字符串，第 1 行注释为 `"keep"`
- **AND** 书签集合不因 `null`/数字注释丢失条目
