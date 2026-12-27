# Tasks

## 1. 复现（红）

- [x] 1.1 新增 Unix 家目录面包屑组件测试；初始点击 `~` 调用 `listDirectory("/~")` 且存在错误父级。

## 2. 实现

- [x] 2.1 导出 `normalizeRemotePath`/`getRemoteParentPath`/`buildRemoteBreadcrumbs`，修复 `~`、Windows 盘符/UNC 与父目录计算；组件改用纯函数。

## 3. 验证

- [x] 3.1 目标 vitest 9 passed；`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build` 全绿。
- [x] 3.2 `openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
