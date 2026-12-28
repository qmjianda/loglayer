# Tasks

## 1. 复现（红）

- [x] 1.1 `InvalidLogFileDialog.test.tsx`「关闭对话框后迟到的重新检查结果不再打开文件或重复关闭」：旧实现在关闭后仍调用 `onOpenFile` 并第二次调用 `onClose`（先红）。
- [x] 1.2 `InvalidLogFileDialog.test.tsx`「关闭/卸载对话框后迟到的转换启动结果会取消后端操作且不轮询」：旧实现未调用取消且继续轮询（先红）。
- [x] 1.3 `InvalidLogFileDialog.test.tsx`「取消请求在途时关闭对话框不会重复发送取消请求」：旧实现关闭时再次发送取消请求（先红）。

## 2. 实现

- [x] 2.1 `InvalidLogFileDialog` 引入 `sessionRef` 会话代次，在重置 effect、关闭、卸载 cleanup 递增。
- [x] 2.2 `handleRecheck`/`handleConvert`/`handleCancelConversion` 在 `await` 后校验 token；过期转换提交调用后端取消；取消请求前清空活动引用、失败且仍有效时恢复。
- [x] 2.3 保持正常转换/取消/重新检查与现有可访问性行为不变。

## 3. 验证

- [x] 3.1 目标测试先红（3 failed）后绿（13 passed）。
- [x] 3.2 前端 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build`、`npm test` 通过。
- [x] 3.3 `openspec-cn validate fix-invalid-log-dialog-async-fence --strict` 通过并归档主规范。
- [x] 3.4 推送分支、PR CI 与 light E2E 全绿后合并。
