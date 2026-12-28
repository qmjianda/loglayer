# Tasks

## 1. 复现（红）

- [x] 1.1 `themeTokenConvergence.test.ts` 新增任意内联 hex 颜色类扫描：旧实现命中 FileTree 多行 `text-[#...]` 先红。
- [x] 1.2 新增 `--fg-muted` 交互表面矩阵对比度：旧实现深色 `--input-bg` 3.69、`--active-bg` 3.96（浅色活动背景 4.31）先红。
- [x] 1.3 新增 RemotePathPicker CSS 语义 Token 解析/明暗状态对比度与规则契约：旧实现硬编码 hex 声明并缺少语义变量先红。

## 2. 实现

- [x] 2.1 调整深/浅 `--fg-muted`（CSS 与 `theme.ts` 同步）使全部交互表面达到 AA。
- [x] 2.2 `RemotePathPicker.css` 收敛为全局语义变量别名，补齐选中行/主按钮状态对比度。
- [x] 2.3 `FileTree.tsx` 徽标迁移到 `theme-*` 语义色并标记 `aria-hidden="true"`。
- [x] 2.4 新增 E2E 明暗主题 RemotePathPicker 计算样式对比度断言。

## 3. 验证

- [x] 3.1 目标 Vitest 先红后绿；相关组件与设计系统测试通过（5 文件 39 passed）。
- [x] 3.2 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build`、`npm test`（138 文件/946 tests）全绿。
- [x] 3.3 本地定向 E2E 明暗主题对比度用例通过（1 passed）+ 既有文件树/浅色主题用例 2 passed（CI light E2E 全量执行）。
- [x] 3.4 `openspec-cn validate fix-theme-contrast-tokens --strict` 通过并归档主规范。
- [x] 3.5 推送分支、PR CI 与 light E2E 全绿后合并。
