# Proposal

## Why

`bookmark-index-validation` 规范明确要求「构造/恢复时过滤负索引，非字符串注释 MUST 归一为空字符串」。旧 Python `BookmarkLayer.__init__` 也按 `self.bookmarks[idx] = value if isinstance(value, str) else ""` 保留条目。

原生 Rust `AppState::load_bookmarks_for_root` 使用 `if let (Ok(idx), Some(comment)) = (k.parse::<u64>(), v.as_str())`：JSON 注释为 `null`/数字/布尔等非字符串时 `v.as_str()` 返回 `None`，整条书签被跳过。工作区文档含脏/旧格式书签（如 `{"0": null, "2": 42}`）时，重新打开文件后这些书签完全消失，用户无法看到或清理标记，也无法恢复默认空注释。

先红：新增宿主测试 `bookmark_restore_normalizes_non_string_comments_to_empty`，工作区存储 `{"0":null,"1":"keep","2":42}` 打开后 `GetBookmarks` 初始返回空数组（期望 3 条，注释分别为 `""`、`"keep"`、`""`）。

## What Changes

- `load_bookmarks_for_root` 解析 u64 键后，注释改为 `v.as_str().unwrap_or("")` 归一为字符串，保留合法键条目；字符串注释原样保留，负索引/非法键仍被过滤。
- 新增宿主端到端测试覆盖非字符串注释（null/数字）归一与字符串注释保留，通过 `GetBookmarks` 断言。

## Capabilities

### Modified Capabilities

- `bookmark-index-validation`：恢复书签时非字符串注释归一为空字符串并保留条目（而不是丢弃书签）。

## Impact

- 本地宿主：`crates/loglayer-local/src/state.rs`、`crates/loglayer-local/src/host.rs`（测试）
- 无协议/前端变化、不改版本号。
