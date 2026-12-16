# Design

## Context

参见 `proposal.md - Why`。当前 `frontend/src/index.css` 同时定义 `:root` / `[data-theme="light"]` 运行时 CSS 变量与手写的 `theme-*` 普通 CSS 类；Tailwind v4 通过 `@tailwindcss/vite` 接入，`tailwind.config.js` 未被加载。普通 CSS 类无法响应 Tailwind 的变体前缀和透明度修饰，构建产物中也不存在 `hover\:bg-theme-hover` 规则。`theme.ts` 中 `DARK_THEME` / `LIGHT_THEME` 与 `LOG_VIEWER_COLORS` 被日志视图与主题切换引用。

## Goals / Non-Goals

**Goals:**
- 用 Tailwind v4 `@theme inline` 将现有语义颜色变量暴露为 `theme-*` 颜色 Token，使 99 处变体与透明度修饰、缺失类名统一直出且继续响应运行时主题切换。
- 迁移少量遗留自定义颜色/变体类，确保源码中不存在不可解析的语义颜色类。
- 用可计算对比度测试锁定深/浅主题核心文本与日志行号 >= 4.5:1，并同步 CSS 与 TS Token。
- 修正 `index.html` 语言声明。

**Non-Goals:**
- 不重构全部组件的硬编码 Tailwind 调色板，不统一 Button/Input 原语。
- 不调整字号体系、间距、圆角、阴影或组件布局。
- 不删除 `tailwind.config.js`、`theme/presets.ts` 或做完整 Token 文件重组（留待后续步骤）。
- 不新增运行时依赖或后端改动。

## Decisions

1. **使用 `@theme inline` 映射现有 CSS 变量，而不是继续补写普通 CSS 类**
   - 在 `index.css` 增加 `@theme inline`，把 `theme-base/surface/elevated/header/hover/active/input/primary/secondary/muted/accent/subtle/default/focus` 映射到现有 `--bg-*`、`--fg-*`、`--border-*`、`--color-primary`、`--hover-bg` 等变量，并移除重复的手写 `theme-*` 普通类。
   - 理由：Tailwind 只为主题 Token 生成状态变体与透明度修饰；`inline` 让生成样式直接引用运行时变量，`[data-theme="light"]` 切换无需重建 CSS。
   - 备选：逐一补 `.hover\:bg-theme-hover:hover` 手工规则（不可维护、无法覆盖所有变体/透明度）；启用 `tailwind.config.js`（与 v4 CSS-first 结构冲突且引用了大量不存在的变量）。均放弃。

2. **保留 `:root` / `[data-theme="light"]` 为运行时变量来源，`theme.ts` 暂不删除**
   - 仅调整数值并保持与 CSS 同步，由契约测试校验同名字段一致。
   - 理由：本次只修复基础可用性与对比度，避免同时做主题文件合并带来的大范围行为变化。

3. **对比度取值（以最差表面为下限计算）**
   - 深色 `--fg-muted`：`#8F969F`（对 `#0D0D0D` 6.51、`#1E1E1E` 5.58、`#2D2D2D` 4.61，保留与 `#A1A1A1` 的层级差）。
   - 浅色 `--fg-muted`：`#526074`（对 `#F8FAFC` 6.11、`#FFFFFF` 6.39、`#E2E8F0` 5.19）。
   - 浅色语义色：`primary`/`info` `#1D4ED8`、`success` `#166534`、`warning` `#92400E`、`error` `#B91C1C`，在三种表面上均 >= 4.5。
   - 日志行号：深色 `GUTTER_TEXT` `#666666` → `#8A8A8A`（对 `#1E1E1E` 4.83）；浅色 `#6E6E6E` 对 `#F3F3F3` 4.60 保持。

4. **遗留类迁移**
   - `hover:bg-hover` → `hover:bg-theme-hover`；`hover:text-secondary` → `hover:text-theme-secondary`；`group-hover:text-primary` → `group-hover:text-theme-primary`；`group-hover:border-muted` → `group-hover:border-theme-default`；`bg-default` → `bg-theme-default`。
   - `focus:border-primary-color` / `border-primary-color` → `focus:border-theme-accent` / `border-theme-accent`（与 `bg-primary-color` 同一 `--color-primary` 值，避免新增重复 Token 名）。

5. **验收测试以静态契约 + 纯函数计算为主**
   - 通过 Node 文件读取解析 `index.css` 与 `index.html`，扫描非测试源码类名；用 WCAG 相对亮度公式计算对比度并导入 `theme.ts` 校验同步。无需启动浏览器，速度快且可直接定位断言的 Token。

## Risks / Trade-offs

- [Tailwind v4 对 `@theme inline` + `color-mix` 透明度修饰的产物路径] → 改完构建后检查 `dist` CSS 包含对应类与声明，必要时改用显式颜色值或保留兼容写法。
- [调整 `--fg-muted` 影响大面积文本层级感知] → 选择仍低于 `--fg-secondary` 的中间亮度，并通过层级值/对比度测试锁定。
- [类名迁移遗漏导致条件分支样式不一致] → 静态测试扫描遗留变体/未定义类名，并在单测覆盖相关组件渲染。
- [删除手写 `theme-*` 普通类后个别类未被扫描生成] → 构建后检查关键类（含 `bg-theme-*`、`text-theme-*`、`border-theme-*`、变体、透明度修饰）均出现在产物中；扫描测试同时保证类名都在 `@theme inline` 有定义。

## Migration Plan

1. 新增契约测试并运行确认失败（红）。
2. 修改 `index.css` 接入 `@theme inline`、调整对比度 Token、迁移组件遗留类、更新 `theme.ts` 与 `index.html`。
3. 运行目标测试、全量前端测试、类型检查、lint、格式检查、构建并抽查构建 CSS。
4. 回滚简单：样式与 Token 改动集中在上述文件，无数据/接口变更。
