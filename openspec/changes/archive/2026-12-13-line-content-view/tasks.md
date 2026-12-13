# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `tests/unit/test_line_content_view.py`：假 LOGIC/Transform 图层下，`read_processed_lines`、`get_search_results_page`（可见/隐藏）、`get_lines_by_indices`、导出返回一致内容。
- [x] 1.2 同文件：长行在渲染/导出截断到 10000B 并带 `... [truncated]`；书签预览最多 200B 且无标记。
- [x] 1.3 同文件：CRLF 清理；重复读取命中 `rendering_cache`；越界视觉索引保持 null 占位（由既有测试覆盖）。
- [x] 1.4 扩展 `tests/unit/test_export_watch.py`：watch reader 校验失败时导出返回 `file_view_unavailable`。
- [x] 1.5 运行新增/相关测试确认失败（红，3 failed / 2 passed）。

## 2. 实现

- [x] 2.1 新增 `backend/loglayer/bridge/line_content.py`：`LineContentView.read_physical/read_visible/iter_visible`。
- [x] 2.2 `_read_processed_lines` 委托 `read_visible`，保留 null 占位、10KB、缓存与 timing 日志。
- [x] 2.3 `_get_lines_by_indices` 委托 `read_physical(max_bytes=200, strip_newlines=True, mark_truncated=False)`。
- [x] 2.4 `get_search_results_page` 的可见/隐藏分支委托 `read_visible`/`read_physical`。
- [x] 2.5 新增 `FileBridge.collect_visible_line_data`（锁 + watch 前后校验 + `file_view_unavailable`）。
- [x] 2.6 `LogExporter` 改用 `collect_visible_line_data`，删除 `_read_line_data` 重复实现，传播错误。
- [x] 2.7 运行验收测试转绿（31 passed）。

## 3. 验证

- [x] 3.1 新增/相关测试 31 passed
- [x] 3.2 `python3 -m pytest -q` 全绿（292 passed / 33.65s）
- [x] 3.3 `ruff check backend tests` 通过
- [x] 3.4 `npm run e2e` 保持 58 passed / 5 deselected（223.26s）
- [x] 3.5 手动验证：启用 Transform 图层后导出内容与屏幕一致；watch 追加时导出不混行（由 `test_line_content_view.py` / `test_export_watch.py` 覆盖）

## 4. 文档与收尾

- [x] 4.1 勾选任务并运行 `openspec-cn validate line-content-view --strict`
- [x] 4.2 归档变更
