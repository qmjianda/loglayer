# Proposal

## Why

`useBookmarks.fetchBookmarks` 只用 `fileId/generation` 过滤旧文件响应，但存在三个同源竞态：

1. 同一文件连续刷新（初始加载 + toggle/comment/clear 后 `refreshTrigger`）时，较早请求的迟到响应会覆盖较新结果，导致刚提交的书签修改被旧数据回滚。
2. `finally` 无条件 `setIsLoading(false)`：切换文件后旧请求完成会提前关闭新文件的加载态。
3. 切换到无文件时清空书签但未关闭 `isLoading`，且旧请求仍可能在未到 effect 前写入状态。

## What Changes

- `useBookmarks` 增加单调请求序号 `requestSeqRef`，每次 `fetchBookmarks` 捕获自身 seq；只有在 seq 最新且 `fileId/generation` 仍匹配时才应用书签/预览/关闭 loading。
- 切换无文件时立即清空状态并关闭 loading；渲染期同步 `fileIdRef`，消除 render→effect 窗口。
- 补 hook 竞态回归测试（旧文件延迟响应、同文件重复刷新乱序、切到 null、旧响应不覆盖新文件）。

## Capabilities

### Modified Capabilities

- `bookmark-index-validation`（或 `layer-interaction` 书签语义）：补充书签异步请求竞态约束。

## Impact

- 前端：`frontend/src/hooks/useBookmarks.ts`、新增 `useBookmarks.test.tsx`。
- 无后端/存储/依赖变更。
