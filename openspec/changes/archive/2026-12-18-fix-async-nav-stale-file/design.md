# Design

## Context

F2 导航与书签面板跳转均为“异步请求行索引 → 同步更新滚动/高亮”。缺少当前文件校验，快速切换文件时迟到响应落在新文件上。PR #59/#80 已处理书签列表请求竞态，但导航请求未覆盖。

## Decisions

- `useBookmarkLogic`：在既有 F2 effect 内使用局部 `cancelled` 标记，cleanup（文件切换、highlightedIndex 重建、卸载）置 true；await 后 `cancelled || targetIdx < 0` 直接返回。同时将冗余嵌套条件收敛。
- `useBookmarks.jumpTo`：调用前捕获 `requestedFileId`，await 后比对 `fileIdRef.current === requestedFileId` 再调用 `onJump`。
- 测试用 deferred Promise 控制后端响应，在请求挂起期间 rerender 切换到新文件，断言旧响应不触发滚动/高亮回调。

## Risks

- 低风险：仅丢弃跨文件/卸载后的过期导航结果；同文件正常导航语义不变。
