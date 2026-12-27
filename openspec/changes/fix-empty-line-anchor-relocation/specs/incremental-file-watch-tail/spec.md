# Spec Delta

## ADDED Requirements

### Requirement: 空行内容锚点按上下文重定位而非空切片哈希精确命中

空引文（空行）内容锚点 MUST NOT 仅凭 `content_hash` 相等就判定 `Exact`（任意空切片哈希恒等）：原偏移 MUST 同时满足前上下文后缀匹配与后上下文前缀匹配才可返回 `Exact`。不满足时必须按锚点保存的原始前/后上下文字节定位候选空行，唯一候选返回 `Relocated` 指向新的空行起始偏移（空范围），多个候选无法消歧或找不到时 MUST 返回 `Dangling`；空行被非空内容替换 MUST 返回 `Dangling`，不得静默标记其他行。

#### Scenario: 文件头插入后空行书签重定位

- **WHEN** 文件 `alpha\n\nomega\n` 的第 1 行（空行，字节 6..6）创建书签锚点，随后文件头插入 `header\n` 并刷新监视
- **THEN** `resolve_anchor` 返回 `Relocated { byte_start: 13, byte_end: 13 }`（新空行起始偏移）
- **AND** `GetBookmarks` 返回 `lineIndex=2` 且 `anchor.dangling=false`

#### Scenario: 空行被非空内容替换

- **WHEN** 原文件 `alpha\n\nomega\n` 的空行在重写后变为 `alpha\nX\nomega\n`
- **THEN** `resolve_anchor` 返回 `Dangling`，不得返回旧偏移 `Exact`

#### Scenario: 无变化或末尾追加保持 Exact

- **WHEN** 文件内容未变或仅在空行之后追加内容（空行偏移 6..6 不变且上下文仍匹配）
- **THEN** `resolve_anchor` 返回 `Exact { byte_start: 6, byte_end: 6 }`
