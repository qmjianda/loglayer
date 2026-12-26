# Proposal

## Why

原生 Rust 宿主书签路径与 `bookmark-index-validation` 规范不一致：

1. `Session::bookmarks_dto()` 返回 `bookmarks` 中全部条目，未按当前源行数过滤；恢复工作区中越界书签（如 3 行文件的 `99`）会出现在 `GetBookmarks` / `GetFileInfo` / `FileLoaded` 事件中（旧实现 `_visible_bookmarks` 会过滤）。
2. `ToggleBookmark` 上界条件为 `line_count == 0 || line_index < line_count`：空文件（行数 0）时任意非负索引都会被认为合法并写入书签；Rust 会话打开后行数已确定，没有任何“尚未完成索引”的阶段，该豁免不成立。
3. `UpdateBookmarkComment` 仅判断 `line_index >= 0` 且存在即更新，越界的脏书签仍可被更新并持久化。

先红：新增 `host::tests::bookmark_index_visibility_and_validation_hide_dirty_entries`，初始失败：恢复的书签含越界 `99`，`FileInfo.bookmarks` 返回 2 条（期望仅有效行 `1`）。

## What Changes

- `Session` 新增 `valid_bookmark_index(line_index: i64) -> Option<u64>`：仅接受 `0 <= line_index < source.line_count()`；空文件无任何合法索引。
- `Session::bookmarks_dto()` 过滤 `line < line_count`，确保 `GetBookmarks`、`GetFileInfo` 与 `FileLoaded` 事件只暴露有效行书签。
- `ToggleBookmark` 与 `UpdateBookmarkComment` 复用 `valid_bookmark_index`：越界/负值/空文件索引不再新增、更新或持久化书签。

## Capabilities

### Modified Capabilities

- `bookmark-index-validation`：恢复的越界书签在读取路径隐藏，空文件与越界索引的 toggle/comment 更新被拒绝且不改持久化数据。

## Impact

- 本地宿主：`crates/loglayer-local/src/state.rs`、`crates/loglayer-local/src/host.rs`
- 协议/前端无变化、不改版本号。
