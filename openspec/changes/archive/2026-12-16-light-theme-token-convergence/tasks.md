# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `frontend/src/styles/themeTokenConvergence.test.ts`：扫描非测试源码禁止硬编码 Tailwind 数值调色板类。
- [x] 1.2 测试验证 `index.css` 中新增语义色变量与 `@theme inline` Token 已注册，且明暗主题文本强调色/实心按钮白字对比度 >= 4.5。
- [x] 1.3 运行 `npx vitest run frontend/src/styles/themeTokenConvergence.test.ts` 确认失败（红）。

## 2. Token 与颜色类迁移

- [x] 2.1 在 `frontend/src/index.css` 新增 `primary-text/primary-strong/danger/danger-strong/warning-strong/violet/cyan/teal` 明暗变量并接入 `@theme inline`。
- [x] 2.2 按显式映射表替换 39 个非测试文件中的蓝/红/绿/警告色/灰/紫青蓝绿调色板类，并补齐菜单悬停白色文字。
- [x] 2.3 抽查关键组件 diff（SettingsPanel、SearchPanel、LayersPanel、LogViewerOverlays、FileTree、InspectorSummary、HelpPanel、Button/Input）确认语义与状态完整。

## 3. DESIGN.md 同步

- [x] 3.1 更新 `DESIGN.md` 新增语义 Token 与浅色分组值，并添加对应组件配方引用。
- [x] 3.2 更新正文 Colors/Components/Do's and Don'ts 说明并运行 `npx -y @google/design.md lint DESIGN.md` 保持 0 errors / 0 warnings。

## 4. 全量验证与收尾

- [x] 4.1 运行目标测试（绿）、`npm test`、`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build` 全部通过。
- [x] 4.2 检查 `dist` 产物 CSS 生成 `hover:bg-theme-accent-strong`、`focus-visible:ring-theme-accent`、`border-theme-danger/40`、`data-[highlighted]:bg-theme-accent-strong`、`focus:ring-offset-theme-base` 等类。
- [x] 4.3 运行 `openspec-cn validate light-theme-token-convergence --strict` 并归档变更，更新主规范。
