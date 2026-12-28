# Tasks

## 1. 复现（红）

- [x] 1.1 `JsonTreeView.test.tsx`「嵌套节点键盘操作不冒泡影响祖先节点」：旧实现按 Enter 于 inner 时 outer 被同时折叠（先红）。
- [x] 1.2 `RemotePathPicker.test.tsx`「关闭后迟到的目录响应不覆盖上次路径记忆」：旧实现将 lastPath 覆盖为 `/tmp/`（先红）。
- [x] 1.3 `RemotePathPicker.test.tsx`「卸载后迟到的目录响应不写入上次路径记忆」：旧实现将 lastPath 覆盖为 `/var/`（先红）。

## 2. 实现

- [x] 2.1 `utils/keyboard.ts` 新增共享 `isSelfTargetedEvent` 并让 `handleActivationKey` 复用；补 `keyboard.test.ts` 契约用例。
- [x] 2.2 `JsonTreeView` 键盘处理器首行校验当前目标，移除底层 button 特判（target 校验已覆盖）。
- [x] 2.3 `RemotePathPicker` 打开 effect 增加 cleanup 递增 `loadRequestRef`，关闭分支复位 loading/error；迟到响应不写状态或 lastPath。

## 3. 验证

- [x] 3.1 目标测试先红（3 failed）后绿（3 文件 20 passed）。
- [x] 3.2 前端 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build`、`npm test` 通过。
- [x] 3.3 `openspec-cn validate fix-ui-keyboard-picker-fences --strict` 通过并归档主规范。
- [x] 3.4 推送分支、PR CI 与 light E2E 全绿后合并。
