# Design

- **根因归类**：「模块级 per-file 缓存的清理生命周期未绑定文件关闭事件」：`processedCache`/`bridgedCounts` 在关闭时清理，但 `useBookmarks` 私有模块缓存只暴露 `invalidateBookmarkCache` 且调用点仅覆盖重新加载/监视刷新。
- **共享防线**：
  - 关闭清理统一落在 `useFileManagement` 的两个关闭入口（`handleFileRemove`、`handleFileClosed`），复用既有导出 `invalidateBookmarkCache`，避免在两个组件分散清理。
  - 关闭后重新打开同 fileId 时 `fetchBookmarks` 缓存未命中 → 清空旧状态并重新请求宿主，不会先闪现关闭前书签。
- **全仓扫描结论**：
  - 模块级有界/无界缓存扫描：`rg "^const .*(new Map|new Set|= \\{\\}|: Record<)" frontend/src/hooks frontend/src/utils frontend/src/store frontend/src/constants`。
  - `scrollMemory` 有 256 LRU 上限；`requestScope.scopes` 固定 scope 名（最多 UI 面板数）；`rendering/registry` matcher/levelMatcher 有上限 LRU（轮 24 已看护）；`bridgedCounts` 关闭时清理；`processedCache` 关闭时删除；`useFileWatch` refs 随会话生命周期；仅 `useBookmarks` 模块级 per-file 缓存无上限且关闭未清理（已修）。
- **不改变**：文件切换缓存复用语义（命中缓存仍立即展示并后台刷新）；书签乐观更新与 RPC 行为。
