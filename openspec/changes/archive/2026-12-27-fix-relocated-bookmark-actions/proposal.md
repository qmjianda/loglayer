# Proposal

## Why

书签锚点在文件头插入/重写后会把书签重定位到新物理行：`Session::bookmarks_dto` 返回 `line_index = 新行号`，但 `session.bookmarks` 仍以旧行号为键。后续按界面显示的新行号操作书签时错位：

- `ToggleBookmark(line_index=新行号)` 查 `bookmarks.contains_key(新行号)` 为 false → 不删除旧书签，反而新增第二个书签，`GetBookmarks` 返回两个指向同一行的条目；
- `UpdateBookmarkComment(line_index=新行号)` 找不到键，注释更新静默失败（持久化不更新）；
- `bookmark_nearest_visual` 直接遍历旧存储键，导航到旧行号而非重定位后的行号。

先红：新增 `host::tests::relocated_bookmark_actions_target_resolved_line`，初始失败：文件头插入一行重定位后，对重定位行 2 更新注释返回的 comment 仍为空串（期望 `"note"`）。

## What Changes

- `state.rs` 新增 `Session::resolved_bookmark_line`（按锚点 Exact/Dangling 保留原键、Relocated 通过 `line_of_byte_offset` 求新行）与 `bookmark_key_for_line`（优先直接键，否则查找重定位后指向目标行的存储键）。
- `host.rs` `ToggleBookmark` 与 `UpdateBookmarkComment` 改为先 `bookmark_key_for_line` 映射再删除/更新对应存储键及锚点，避免重复书签与注释丢失。
- `bookmark_nearest_visual` 使用重定位后的行号排序去重后再做前后导航。
- 新增 Unix 回归测试覆盖头部插入→锚点重定位→更新注释→再次 toggle 移除。

## Capabilities

### Modified Capabilities

- `incremental-file-watch-tail`：锚点重定位后的书签在评论更新、toggle 与最近书签导航中必须按解析后的物理行定位同一存储书签。

## Impact

- 本地宿主：`crates/loglayer-local/src/state.rs`、`crates/loglayer-local/src/host.rs`
- 协议/前端无变化、不改版本号。
