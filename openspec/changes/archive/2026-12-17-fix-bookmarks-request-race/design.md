# Design

## Context

`useBookmarks` 负责当前文件书签与预览加载，`fetchBookmarks` 异步调用 `getBookmarks` 与 `getLinesByIndices`。`refreshTrigger` 变化会在同一文件触发新一轮请求；当前仅按 `fileIdRef`/`generationRef` 校验，无法区分同一文件的新旧请求，且 `finally` 无守卫。

## Decisions

- 每次 `fetchBookmarks` 执行 `const seq = ++requestSeqRef.current`；校验函数 `isCurrent()` 同时检查 `requestSeqRef.current === seq`、`fileIdRef.current === activeFileId`、`generationRef.current === fileGeneration`。
- `getBookmarks` 返回后、`getLinesByIndices` 返回后均校验 `isCurrent()`；`finally` 仅在 `isCurrent()` 时 `setIsLoading(false)`。
- 无文件分支：`++requestSeqRef` 使在途请求失效，清空 bookmarks/previews 并 `setIsLoading(false)`。
- 在 hook 渲染体同步 `fileIdRef.current = activeFileId`，避免切换文件渲染到 effect 之间旧响应被误判为当前文件。
- 新增 `useBookmarks.test.tsx` 使用 deferred promise 控制返回顺序，验证旧响应不覆盖新文件/新请求、loading 不被旧请求提前关闭、切 null 清理状态。

## Non-Goals

- 不改变模块级书签缓存结构与后端 API；不新增取消请求（AbortController）。
