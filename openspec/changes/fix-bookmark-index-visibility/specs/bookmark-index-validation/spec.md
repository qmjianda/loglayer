# Spec Delta

## ADDED Requirements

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
