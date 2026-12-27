# Proposal

## Why

书签锚点因文件头插入重定位后，`GetBookmarks` 返回解析后的新行号（如原第 1 行书签显示在第 2 行），但存储键仍为旧行号 1。`Session::bookmark_key_for_line` 先做「存储键 == 请求行号」的直接命中：

```rust
if self.bookmarks.contains_key(&line_index) { return Some(line_index); }
```

于是旧存储行号 1（此时对应新内容 `alpha` 行、显示无书签）上的操作会错误命中已重定位到第 2 行的书签：

- `UpdateBookmarkComment(lineIndex=1, "wrong")` 把注释写到第 2 行原书签上；
- `ToggleBookmark(lineIndex=1)` 删除第 2 行原书签而不是在第 1 行新增；且即使绕过直接命中，存储键 1 仍被占用，直接插入会覆盖原书签。

先红：新增宿主测试 `relocated_bookmark_old_key_actions_do_not_target_relocated_entry`，文件头插入后对第 1 行 `UpdateBookmarkComment("wrong")` 得到第 2 行书签注释变为 `"wrong"`（期望保持 `""`；随后在第 1 行新增书签应得到 1、2 两行各一条）。

## What Changes

- `bookmark_key_for_line` 的直接键改为仅在 `resolved_bookmark_line(line_index) == line_index` 时命中；否则按排序存储键查找锚点解析到目标行的键。
- 新增 `Session::prepare_bookmark_insert(line_index)`：插入新书签前若目标键被已重定位到其他行的书签占用，则把该书签迁移到解析后的物理行并刷新其锚点（目标行已有书签或无法解析时保留原状返回 false，不丢数据）。
- `ToggleBookmark` 仅在 `prepare_bookmark_insert` 成功时插入新书签并保存书签/锚点；更新注释与旧行号操作只定位锚点解析到该行的存储键。
- 新增宿主测试覆盖旧键行号更新注释不误改、旧键行号切换新增书签与重定位书签共存。

## Capabilities

### Modified Capabilities

- `incremental-file-watch-tail`：书签操作按锚点解析后的物理行寻址；旧存储键行号不得误删/误改已重定位书签，新书签插入前迁移冲突的已重定位键。

## Impact

- 本地宿主：`crates/loglayer-local/src/state.rs`、`crates/loglayer-local/src/host.rs`
- 无协议/前端变化、不改版本号。
