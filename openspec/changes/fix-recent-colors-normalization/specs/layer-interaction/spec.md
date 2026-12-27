# Spec Delta

## ADDED Requirements

### Requirement: 最近使用色读取规范化

从 `localStorage` 读取最近使用色时 MUST 逐条校验：仅保留合法 6 位 HEX 颜色字符串并归一为小写；MUST 按首次出现顺序去重；结果 MUST 最多保留 `RECENT_COLORS_LIMIT`（8）条；非数组载荷、非法颜色与非字符串条目 MUST 被丢弃，不得抛异常。添加同色（含大小写不同写法）时 MUST 只保留一条并置顶。

#### Scenario: 损坏存储归一为小写去重前 8 条

- **WHEN** 存储的最近使用色数组含 `#EF4444`、`#ef4444`、非法字符串、多条大写 HEX 与超过 8 条有效颜色
- **THEN** `getRecentColors()` 返回小写归一、去重后的前 8 条合法颜色
- **AND** 非法与非字符串条目被丢弃

#### Scenario: 归一后添加同色去重置顶

- **WHEN** 存储含大写 `#EF4444`，随后调用 `addRecentColor('#ef4444')`
- **THEN** 最近使用色中 `#ef4444` 只出现一次且位于首位，列表不超过 8 条
