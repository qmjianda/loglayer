# bookmark-index-validation Specification

## Purpose

书签只接受非负整数行索引；API 在行数已知时校验上界，恢复时过滤负键与非字符串注释，`get_bookmarks` 与最近书签导航只考虑当前文件有效范围，避免脏数据导致跳转到 -1 或不存在行。

## Requirements

### Requirement: 书签索引与注释校验

书签图层与 API SHALL 只接受非负整数行索引；布尔、非整数、负值与超出当前文件行数的索引 MUST 被拒绝且不改变书签集合。构造/恢复时 MUST 过滤负索引，非字符串注释 MUST 归一为空字符串。`get_bookmarks` MUST 只返回当前文件行数范围内的书签。最近书签导航 MUST 只考虑有效范围，无有效书签时返回 -1。

#### Scenario: API 拒绝非法索引

- **WHEN** 对 3 行文件调用 toggle 书签，索引为 -1、3 或 true
- **THEN** 书签集合不变；索引 1 可正常添加/移除

#### Scenario: 脏数据恢复

- **WHEN** 恢复的书签字典包含 `-1`、超出范围的行与 `null` 注释
- **THEN** 负索引与 `null` 注释不会导致异常；`get_bookmarks` 只展示有效行

#### Scenario: 最近书签导航

- **WHEN** 书签集合含 -1、1、99，当前行为 0
- **THEN** next/prev 均导航到有效书签 1，不返回 -1

#### Scenario: 注释更新

- **WHEN** 对越界行更新注释
- **THEN** 不新增书签；对合法书签更新注释成功
