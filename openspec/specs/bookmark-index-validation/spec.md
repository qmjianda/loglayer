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

### Requirement: 书签越界条目在读取路径隐藏且所有写入入口校验当前行数

宿主读取书签（`GetBookmarks`、文件快照/加载事件）MUST 只返回 `0 <= line_index < 当前源行数` 的条目，即使工作区恢复数据包含越界键；`ToggleBookmark` 与 `UpdateBookmarkComment` MUST 使用同一有效性判定拒绝负索引、越界索引与空文件（行数 0）的任何索引，且被拒绝的请求不得修改内存集合或持久化工作区文档。

#### Scenario: 恢复脏书签仅展示有效行

- **WHEN** 工作区书签 JSON 含 `-1`、`1`（"ok"）与 `99`（"dirty"），当前文件只有 3 行
- **THEN** 打开文件后的快照与 `GetBookmarks` 仅返回第 1 行书签（comment="ok"）
- **AND** 负数与越界条目不出现在响应中

#### Scenario: 越界/空文件的写入被拒绝

- **WHEN** 对 3 行文件的索引 99 调用 `UpdateBookmarkComment` 或 `ToggleBookmark`
- **THEN** 书签列表保持不变，持久化 JSON 中索引 99 的注释仍为原值
- **WHEN** 对空文件（0 行）索引 0 调用 `ToggleBookmark`
- **THEN** 书签集合保持为空

### Requirement: 恢复书签时非字符串注释归一为空字符串并保留条目

工作区恢复书签时，对非负整数键的条目 MUST 保留该行标记：注释值为字符串时 MUST 原样保留；注释值为非字符串（`null`、数字、布尔、对象、数组等）时 MUST 归一为空字符串，MUST NOT 因注释类型非法而丢弃整条书签。负键/非整数键仍 MUST 被过滤。

#### Scenario: 非字符串注释归一且字符串保留

- **WHEN** 工作区文档存储 `bookmarks.app.log` 为 `{"0":null,"1":"keep","2":42}` 并打开 3 行日志文件
- **THEN** `GetBookmarks` 返回 3 条书签：第 0、2 行注释为空字符串，第 1 行注释为 `"keep"`
- **AND** 书签集合不因 `null`/数字注释丢失条目

### Requirement: 前端书签写入与跳转入口校验行索引

`useBookmarks` 的 `toggle`、`updateComment` 与 `jumpTo` MUST 仅接受非负安全整数行索引（0-based 物理行）；`undefined`、`NaN`、负数、小数或非数值索引 MUST 被拒绝且不修改乐观状态/模块级缓存、不发送书签 RPC 或跳转请求。

#### Scenario: 非法行索引不污染书签状态与请求

- **WHEN** 调用方以 `undefined`、`NaN`、-1 或 1.5 调用 `toggle`/`updateComment`，或以 `NaN` 调用 `jumpTo`
- **THEN** 不调用 `toggleBookmark`/`updateBookmarkComment`/`revealPhysicalLine`
- **AND** 当前书签状态不被写入 `"undefined"` 等脏键
