# Proposal

## Why

- `useBookmarks` 使用模块级 `Map<fileId, {bookmarks, previews, anchors}>` 缓存跨 hook 实例共享，但只在重新索引/fileLoaded 与 watch 刷新时失效，文件关闭路径（`handleFileRemove`/`handleFileClosed`）只清理 `bridgedCounts` 与 `processedCache`，从不删除书签缓存条目。
- 长时间会话反复打开/关闭不同文件时，已关闭文件的完整书签/预览/锚点数据永久滞留（内存随打开过文件数无界增长）；同一 fileId 重新打开时还可能先同步展示关闭前的陈旧缓存值。

## What Changes

- `useFileManagement` 的两个关闭入口（标签移除 `handleFileRemove` 与 dockview 面板关闭 `handleFileClosed`）统一调用既有 `invalidateBookmarkCache(fileId)`，与计数/处理缓存清理保持一致。
- 先红后绿测试：关闭路径失效调用契约 + `invalidateBookmarkCache` 后重新挂载不展示旧缓存且重新拉取。

## Capabilities

### Modified Capabilities

- `bookmark-state-isolation`：新增文件关闭时清理模块级书签缓存要求。

## Impact

- 仅前端 `useFileManagement.ts` 与对应测试；不改书签 RPC/后端持久化、协议/README/HelpPanel/版本号/依赖。
