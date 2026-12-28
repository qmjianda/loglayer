# Design

## 根因与防线

- 根因归类：「主题语义 Token 单一事实源未贯穿自定义组件 CSS 与内联颜色类，且 WCAG AA 对比度契约测试只覆盖部分基础表面 `theme-*` 类」。
- 共享防线：
  1. 全局语义 Token 仍是唯一颜色源；`RemotePathPicker.css` 的 `--rpp-*` 仅作为别名指向 `--bg-*`/`--fg-*`/`--color-*`，随着 `[data-theme]` 自动切换，不再维护第二套明暗值。
  2. 交互表面（输入框、悬停、活动）纳入 `--fg-muted` 对比度矩阵，避免组件级逐个修补。
  3. 静态守卫扩展为拒绝任意 `*-[#hex]` Tailwind 颜色类，防止内联调色板绕过数值调色板检查。
  4. E2E 在真实浏览器计算明暗主题下 RemotePathPicker 实际渲染前景/背景对比度（包括 `::placeholder` 与 `data-selected` 行），验证状态层叠而非仅变量定义。

## 设计取舍

- 未替换 `RemotePathPicker.css` 结构，仅收敛颜色变量与选中/按钮状态，保持既有键盘、焦点与 DOM 契约。
- 文件树徽标使用已通过双主题 WCAG AA 的语义强调色（`danger`/`warning`/`success`/`cyan`/`teal`/`accent-text`/`violet`），并标记装饰性 `aria-hidden`，避免读屏重复朗读图标字符。
- `--fg-muted` 仅调整明度以通过全部交互表面，不改变色相体系；`theme.ts` 同步更新并由既有同源测试约束。

## 验证

- 先红：新增共享测试 3 条在旧实现失败（内联 hex 类命中 FileTree、深色 `--fg-muted` 在 `--input-bg` 为 3.69、RemotePathPicker 硬编码 hex 文本/背景）。
- 后绿：目标 Vitest、既有设计系统测试、E2E 明暗主题对比度测试、前端全量门禁。
