# Tasks

## 1. 复现（红）

- [x] 1.1 `useFileManagement.test.tsx`：`handleFileRemove`/`handleFileClosed` 未调用 `invalidateBookmarkCache` 在旧实现先红。
- [x] 1.2 `useBookmarks.test.tsx`：`invalidateBookmarkCache` 后重新挂载不展示旧缓存且重新请求用例（现有 API 语义锁定）。

## 2. 实现

- [x] 2.1 `useFileManagement` 两个关闭入口统一调用 `invalidateBookmarkCache(fileId)`。

## 3. 验证

- [x] 3.1 目标测试先红（useFileManagement 1 failed）后绿（7 文件 71 passed）。
- [x] 3.2 前端 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build`、`npm test` 通过。
- [x] 3.3 `openspec-cn validate fix-bookmark-cache-close-cleanup --strict` 通过并归档主规范。
- [x] 3.4 推送分支、PR CI 与 light E2E 全绿后合并。
