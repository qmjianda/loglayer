# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `useBookmarks.test.tsx`：同一文件重复刷新乱序返回时，较早响应不覆盖较新书签/预览。
- [x] 1.2 `useBookmarks.test.tsx`：切换到新文件后旧文件请求 finally 不提前关闭新文件 isLoading。
- [x] 1.3 `useBookmarks.test.tsx`：切换到 null 文件时清空书签并关闭 isLoading，旧请求迟到不再写入。
- [x] 1.4 `useBookmarks.test.tsx`：旧文件迟到响应不覆盖新文件书签（既有行为回归）。
- [x] 1.5 运行新增测试确认失败（红）。

## 2. 实现

- [x] 2.1 `useBookmarks.ts` 增加 requestSeq 守卫、无文件分支清理 loading、渲染期同步 fileIdRef。
- [x] 2.2 finally 仅在当前请求仍有效时关闭 loading。

## 3. 验证

- [x] 3.1 目标 vitest、tsc、lint、format:check、build 全绿。
- [x] 3.2 全量 vitest、pytest、ruff 全绿。
- [x] 3.3 相关 e2e（right inspector/bookmarks）通过。
- [x] 3.4 `openspec-cn validate fix-bookmarks-request-race --strict` 通过并归档。
