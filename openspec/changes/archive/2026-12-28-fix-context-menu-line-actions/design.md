# Design

- **根因归类**：
  1. 右键菜单在 `handleContextMenu` 中无条件记录显示索引 `data-log-index`，浮层再用 `line?.index ?? contextMenu.lineIndex!` 兜底：骨架行尚未加载 `DisplayRow` 时把可视索引当物理行号写入书签；空白区域把 `undefined` 传入 `useBookmarks`，乐观状态写入 `"undefined"` 键并向宿主发送缺少字段的请求。
  2. “展开 JSON”依据 `contextMenu.text || lineContent` 判定可用性，但浮层渲染始终只读取行内容，选中文本与行内容语义不一致会导致无效弹出。
  3. `useBookmarks` 是全部书签 UI 写入/跳转的共享出口，但只校验 `activeFileId`，未校验行索引，脏调用可污染模块级 per-file 缓存。
- **共享防线**：
  - `LogViewer` 菜单入口按“存在已解析行或存在选区”决定是否打开；`lineIndex` 仅在已解析行时写入。
  - `LogViewerOverlays` 统一以 `lineAt` 解析物理行并只在该行存在时渲染行操作/JSON 展开；不再存在 `line?.index ?? lineIndex!` 兜底。
  - `useBookmarks` 增加 `isValidLineIndex`（`Number.isSafeInteger && >= 0`）守卫 `toggle`/`updateComment`/`jumpTo`，与后端 `valid_bookmark_index` 语义一致。
- **全仓扫描结论**：
  - `rg "data-log-index|onToggleBookmark|onUpdateBookmarkComment|toggleBookmark\\(|lineIndex!"` 前端全部入口：行点击/双击仅在有物理行号时调用；`InspectorBookmarks` 使用服务端解析后的 `lineIndex`；仅 `LogViewerOverlays` 存在兜底（已修）。
  - `updateComment`/`toggle`/`jumpTo` 共用 `useBookmarks` 出口，守卫覆盖所有 UI 调用方；`clear` 无需行号。
- **不改变**：右键菜单视口避让/键盘导航/Escape 隔离、`LogViewerOverlays` 拆分结构、后端书签索引校验与持久化语义、主题 token。
