# Proposal

## Why

前端仍有 283 处硬编码 Tailwind 数值调色板类（分布在 39 个非测试文件），如 `bg-blue-600`、`text-red-500`、`text-gray-400`、`bg-amber-600`。这些颜色不随 `data-theme="light"` 切换，浅色主题下既无法保持对比度，也会破坏刚固化的语义 Token 体系（`DESIGN.md` / `@theme inline`）。

## What Changes

- 新增语义强调色 CSS 变量并接入 Tailwind v4 `@theme inline`：`primary-text`、`primary-strong`、`danger`、`danger-strong`、`warning-strong`、`violet`、`cyan`、`teal`（含明暗主题值），用于文本、边框、焦点环、半透明状态层与实心按钮。
- 将所有非测试前端 `.ts/.tsx` 中的数值 Tailwind 调色板类（`blue-*` / `red-*` / `green-*` / `amber-*` / `yellow-*` / `orange-*` / `gray-*` / `slate-*` / `purple-*` / `cyan-*` / `teal-*` / `emerald-*`）迁移为语义 Token 与状态变体（如 `hover:bg-theme-accent-strong`、`border-theme-danger/40`、`text-theme-warning`）。
- 补强实心按钮对比度：主操作蓝、危险红、警告琥珀的实心按钮分别使用 `-strong` Token + 白色文字；Hover 使用亮度滤镜而非降对比色阶；菜单项悬停选中态统一白色文字。
- 同步更新 `DESIGN.md` 新增 Token/组件配方并重新通过 `@google/design.md lint`。
- 新增契约测试：禁止非测试源码出现硬编码数值调色板类，并验证新语义色在明暗主题下满足 WCAG AA。

## Capabilities

### New Capabilities

- `theme-token-convergence`: 界面颜色类必须走语义 Token、明暗主题强调色可读对比度与状态变体生成契约。

### Modified Capabilities

（无）

## Impact

- 样式：`frontend/src/index.css`（新增 CSS 变量与 `@theme inline` Token）
- 组件：39 个前端组件/入口文件的颜色工具类替换（仅类名，不改逻辑/结构）
- 文档：`DESIGN.md` 同步新 Token 与组件配方，重新 lint
- 测试：新增 `frontend/src/styles/themeTokenConvergence.test.ts`
- 不影响后端、API、依赖或运行时数据；文件类型图标色与用户标注色板（`constants/colors.ts`）等非 Tailwind 调色板类保持不动
