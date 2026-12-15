# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `useFileActions.test.ts`：
  - dockApiRef.current=null 时 openFileInEditor 仍调用 handleFileActivate；
  - dock API 可用时 addPanel 被调用且 handleFileActivate 仅一次。
- [x] 1.2 运行目标测试确认失败（红）。

## 2. 实现

- [x] 2.1 将 handleFileActivate 移到 dock 检查之前；移除末尾重复调用。
- [x] 2.2 保持已有面板激活/新建面板逻辑。

## 3. 验证与收尾

- [x] 3.1 目标 vitest 先红后绿；全量 `npm test` 通过
- [x] 3.2 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build`
- [x] 3.3 `openspec-cn validate file-activation-resilience --strict` 并归档
