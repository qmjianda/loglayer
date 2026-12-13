# Proposal

## Why

后端存在四套行内容读取实现：渲染路径（`_read_processed_lines`，10KB 截断 + Transform + 缓存）、搜索分页（可见行走渲染路径，隐藏行直接读）、书签预览（`_get_lines_by_indices`，200B、无 Transform）、导出（`export.py`，全量、无 Transform、无 `read_lock`）。它们对 CRLF、截断、Transform 的处理不一致；导出在 watch 追加/轮转时没有版本校验，可能混入新旧文件内容，也可能把本应被 Transform 屏蔽的内容原样导出。

## What Changes

- 新增 `backend/loglayer/bridge/line_content.py` 的 `LineContentView`：
  - `read_physical`：物理行 offset → bounded decode → LOGIC/Transform → 可选截断标记。
  - `read_visible`：视觉索引 → 物理索引 → `rendering_cache`。
  - `iter_visible`：导出用的一致顺序迭代，不写渲染缓存。
- `file_bridge.py` 的渲染、搜索分页、书签预览改为委托 `LineContentView`；保留现有响应结构（`content`/`text`、null 占位、10KB/200B 上限）。
- 新增 `FileBridge.collect_visible_line_data(file_id, max_lines)`：在 `session.read_lock` 内读取，并在前后校验 watch baseline；文件变化时返回 `file_view_unavailable`。
- `export.py` 改为使用该收集器；导出应用与视图相同的 Transform；不可用时返回明确错误，不输出混行。
- 新增 `tests/unit/test_line_content_view.py`，并扩展 `tests/unit/test_export_watch.py`。

## Capabilities

### New Capabilities

- `line-content-view`: 统一物理行/可见行读取语义（decode、CRLF、Transform、截断、缓存、null 占位）。

### Modified Capabilities

- `export-visible-view`: 新增“导出一致快照与内容变换”要求（watch 变化时返回 `file_view_unavailable`，导出内容应用 Transform）。

## Impact

- 新增 `backend/loglayer/bridge/line_content.py`
- `backend/loglayer/bridge/file_bridge.py`
- `backend/loglayer/export.py`
- 测试：`tests/unit/test_line_content_view.py`、`tests/unit/test_export_watch.py`
- 响应结构保持兼容；导出内容在启用 Transform 时会与屏幕一致（行为修正）
