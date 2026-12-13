# Design

## Context

`_read_processed_lines` 在 `_read_session_view` 的 `session.read_lock` 内执行，负责视觉索引 → 物理索引、10KB 截断、Transform、`rendering_cache` 与 null 占位。`_get_lines_by_indices` 走同一个锁，但只读 200B、不做 Transform。`get_search_results_page` 在锁内，可见行走 `_read_processed_lines`，隐藏行直接读 10KB 原文。`LogExporter` 完全绕过锁与版本校验，直接读 `line_offsets` / `session.read_bytes`，并且不应用 Transform。

`WatchReader.validate(baseline)` 可以判断 watch 文件是否仍与索引基线一致；`_read_session_view` 已在读取前后各校验一次，失败时清空 `rendering_cache` 并返回 `file_view_unavailable`。

## Decisions

1. **新建 `LineContentView`，不把逻辑继续堆进 `FileBridge`**
   - 职责单一：给定 session，读取一行/一页行内容。
   - `file_bridge` 只负责会话查找、锁、版本校验、JSON 包装。
   - 不新增第三方依赖。

2. **读接口**
   - `read_physical(physical_idx, max_bytes=10000, strip_newlines=False, mark_truncated=True)`：越界/不可读返回 `None`；按 `max_bytes` 有界读取；`mark_truncated` 控制是否追加 `... [truncated]`。
   - `read_visible(visual_idx, max_bytes=10000)`：命中 `rendering_cache` 直接返回；否则视觉→物理后调用 `read_physical`，写回缓存。
   - `iter_visible(max_lines)`：按当前 `visible_indices`（或全量）顺序产出 `(physical, visual_or_none, content)`；导出用，不写缓存。

3. **Transform 统一在 `read_physical` 内执行**
   - 只应用 `LayerStage.LOGIC` 的 `process_line`，与现有渲染路径一致。
   - `ProcessedLine.content` 取 content；字符串直接使用。
   - 书签预览也应用 Transform，保证“看到什么就复制/预览什么”。

4. **导出走 `FileBridge.collect_visible_line_data`**
   - 在 `session.read_lock` 内取 `visible_indices`/`line_offsets`/`size` 的稳定视图，前后各 `WatchReader.validate` 一次。
   - 失败返回 `(lines, truncated, "file_view_unavailable")`；`LogExporter` 不再直接访问 `bridge._sessions`。
   - 锁内完成 100k 行收集会阻塞 watch 提交，但导出是显式用户操作，优先一致性；后续若需要可改为快照 + 末尾校验。

5. **保留现有契约**
   - `read_processed_lines` 的定长 null 占位、10KB 截断、`rendering_cache` 语义不变。
   - `get_lines_by_indices` 仍返回 `{index, text}`，最多 200B、最多 100 行。
   - 搜索分页仍返回 `rank/visualIndex/content/hidden`，隐藏行仍可预览。
   - 导出上限 100000 行与三种格式不变。

## Test Strategy

- `tests/unit/test_line_content_view.py`：
  - 假 Transform 图层下，四条读取路径内容一致；
  - 长行 10KB 截断 + 200B 书签预览；
  - CRLF 清理；
  - 重复读取命中 `rendering_cache`；
  - 越界视觉索引保持 null 占位。
- `tests/unit/test_export_watch.py`：
  - watch reader 第二次 `validate` 抛 `OSError` 时，导出返回 `file_view_unavailable`；
  - 正常 watch 导出仍包含可见行。
- 回归：`pytest`、`ruff`、`npm run e2e` 58 例。

## Risks / Trade-offs

- **行为修正**：导出/书签预览开始应用 Transform，属于有意的安全/一致性修正；现有无 Transform 的测试不受影响。
- **长行导出**：超过 10000 字节的行会被截断并标记，避免单行耗尽内存；这是行为变化，需在发布说明中注明。
- **锁粒度**：导出锁内遍历 100k 行可能让 watch 短暂停顿；一致性优先，后续可评估快照方案。
- **缓存键**：`rendering_cache` 仍以视觉索引为 key；`visible_indices` 变化时现有代码已清空缓存，本次不改变。
