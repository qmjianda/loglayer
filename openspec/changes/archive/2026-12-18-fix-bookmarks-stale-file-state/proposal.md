# Proposal

## Why

`useBookmarks` 在文件切换且目标文件无缓存时，只发起异步 `getBookmarks` 请求，没有清空上一文件的书签/预览 state：

- 从已加载书签的文件 A 切到未缓存文件 B，B 的书签请求返回前，`bookmarks` 仍是 A 的数据；
- `LogViewer` 会把 A 的书签标记/背景渲染到 B 的行号上，造成跨文件书签状态泄漏（缓存失效后重新索引/刷新时同样如此）。

## What Changes

- `fetchBookmarks` 在未命中缓存时同步清空 `bookmarks` 与 `previews`，命中缓存仍立即展示缓存值；
- 新增回归测试：A 已加载书签 → 切到 B（请求挂起）立即清空，B 返回后显示 B 的结果。

## Capabilities

### Modified Capabilities

- `bookmark-state-isolation`（新增）：文件切换/缓存失效时书签与预览状态隔离契约。

## Impact

- 前端：`frontend/src/hooks/useBookmarks.ts`、`useBookmarks.test.tsx`。
