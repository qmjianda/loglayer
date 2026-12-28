# Proposal

## Why

- 主题可访问性防线只覆盖三种基础表面与 `theme-*` 类，遗漏交互表面（`--input-bg`/`--hover-bg`/`--active-bg`）：深色 `--fg-muted` 在输入框背景对比度仅 3.69:1、活动背景 3.96:1，导致 `placeholder:text-theme-muted` 等实际输入提示低于 WCAG AA 4.5:1；浅色主题活动背景同样不足（4.31:1）。
- 自研组件 `RemotePathPicker.css` 复制了一套独立十六进制调色板，绕过全局语义 Token 与对比度测试：深色次要文本在弹层背景 3.00:1、选中行路径/大小 1.91:1、面包屑链接 3.68:1，浅色错误文本 2.46:1、主按钮 hover 白字 3.95:1。
- `FileTree` 文件类型徽标使用 `text-[#...]` 任意内联十六进制颜色类，静态守卫仅扫描 Tailwind 数值调色板类而漏检，浅色主题下 `#facc15` 等徽标在白色背景对比度不足 2:1。

## What Changes

- `frontend/src/index.css` 与 `frontend/src/theme.ts`：调整深色 `--fg-muted` 为 `#a3a9b3`、浅色为 `#475569`，使弱化文字在所有交互表面与基础表面均达到 WCAG AA 4.5:1（CSS 与 TS Token 保持同源一致）。
- `frontend/src/components/RemotePathPicker.css`：移除独立调色板与 light 覆写块，全部颜色映射到全局语义变量（背景/文本/强调/危险/实心按钮/选中行），补齐选中行路径、大小、图标使用 `--rpp-on-accent` 与主按钮使用 `--rpp-accent-bg` + hover 降亮。
- `frontend/src/components/FileTree.tsx`：文件类型文字徽标迁移到 `theme-*` 语义色类，装饰性图标容器/独立徽标标记 `aria-hidden="true"`。
- 共享守卫 `frontend/src/styles/themeTokenConvergence.test.ts` 新增：任意内联 hex 颜色类扫描、`--fg-muted` 交互表面矩阵对比度、RemotePathPicker CSS 语义变量解析与明暗状态对比度/结构契约。
- `tests/e2e/test_custom_widgets.py` 新增真实浏览器明暗主题下 RemotePathPicker 输入/占位/面包屑/按钮/列表项/选中项对比度断言。

## Capabilities

### Modified Capabilities

- `theme-token-convergence`：新增交互表面与自定义组件调色板对比度要求、任意内联 hex 颜色类扫描要求。

## Impact

- 仅前端主题 Token、自定义 CSS、文件树徽标、测试与 OpenSpec；无协议、后端、RPC、版本号或依赖变更。
