# Proposal

## Why

书签 API 与图层当前接受任意 `line_index`：负值、超出文件行数、布尔值都会写入书签字典；从工作区恢复的脏数据（负键、非字符串注释）也会原样进入图层。后果是 `get_nearest_bookmark_index` 可能返回 `-1` 或跳到错误行（实测 prev 从 0 开始命中负值书签直接返回 -1），书签列表也可能展示不存在的行号。

## What Changes

- `BookmarkLayer` 构造时过滤负索引与非字符串注释；`toggle`/`set_comment` 拒绝负值、非整数（含布尔）。
- `get_nearest_index` 接受 `line_count`，只在实际行号范围内查找；无有效书签返回 -1。
- `BookmarkPipeline.toggle_bookmark` / `update_bookmark_comment` 校验索引为合法整数且 `0 <= idx < line_count`；`get_bookmarks` 过滤超出当前行数的历史书签。
- 新增单测覆盖 API 拒绝、脏数据恢复过滤、最近书签忽略越界项、注释更新边界。

## Capabilities

### New Capabilities

- `bookmark-index-validation`: 书签行号与注释的输入/持久化校验，以及导航时的有效范围过滤。

### Modified Capabilities

（无）

## Impact

- 后端：`backend/loglayer/builtin/bookmark.py`、`backend/loglayer/search_mixin.py`
- 测试：`tests/unit/test_bookmark_index_validation.py`
