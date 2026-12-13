# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `useFileManagement.test.tsx`：同一 `act` 内先 `handleFileActivate('f1')`（closed）再 `applyFileLoaded('f1')`，断言接受、`wasOpen=true`、count 写入、激活。
- [x] 1.2 同文件：`mergeFileLoaded(..., allowAppend=true)` 允许未知非 CLI 文件追加；默认仍拒绝。
- [x] 1.3 现有“关闭文件迟到信号忽略”用例保持绿。
- [x] 1.4 红证据：整套 e2e 偶发 `test_workspace_search_opens_file_at_line` 失败（b.log 打开后变 closed），单独复跑通过；修复后 11 个 hook 测试通过。

## 2. 实现

- [x] 2.1 `useFileManagement` 增加 `openingFileIdsRef`，在 `handleFileActivate` / `addNewFiles` 调 `openFile` 前 add。
- [x] 2.2 `applyFileLoaded` 使用 opening 标记放宽关闭/未知判断；接受后 delete。
- [x] 2.3 `markFileLoaded`、`handleFileRemove`、`handleFileClosed`、打开失败路径 delete。
- [x] 2.4 `mergeFileLoaded` 增加 `allowAppend` 参数。
- [x] 2.5 运行测试转绿（11 passed）。

## 3. 验证

- [x] 3.1 `npx tsc --noEmit`
- [x] 3.2 `npm run lint` / `npm run format:check`
- [x] 3.3 `npm test` 全绿（67 files / 360 tests，248.95s）
- [x] 3.4 `npm run e2e` 58 passed / 5 deselected（223.26s，含 `test_workspace_search_opens_file_at_line`）
- [x] 3.5 `openspec-cn validate fix-file-loaded-reopen-race --strict`

## 4. 收尾

- [x] 4.1 归档变更
