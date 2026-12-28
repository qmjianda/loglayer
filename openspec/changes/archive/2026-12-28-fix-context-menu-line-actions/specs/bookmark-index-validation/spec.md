## ADDED Requirements

### Requirement: 前端书签写入与跳转入口校验行索引

`useBookmarks` 的 `toggle`、`updateComment` 与 `jumpTo` MUST 仅接受非负安全整数行索引（0-based 物理行）；`undefined`、`NaN`、负数、小数或非数值索引 MUST 被拒绝且不修改乐观状态/模块级缓存、不发送书签 RPC 或跳转请求。

#### Scenario: 非法行索引不污染书签状态与请求

- **WHEN** 调用方以 `undefined`、`NaN`、-1 或 1.5 调用 `toggle`/`updateComment`，或以 `NaN` 调用 `jumpTo`
- **THEN** 不调用 `toggleBookmark`/`updateBookmarkComment`/`revealPhysicalLine`
- **AND** 当前书签状态不被写入 `"undefined"` 等脏键
