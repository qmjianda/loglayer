# Design

## Context

参见 `proposal.md - Why`。上一步已完成 `@theme inline` 语义 Token 可生成变体/透明度修饰、对比度契约、字号下限与弹窗可访问性，并生成 `DESIGN.md`。当前 39 个非测试文件仍有 283 处 `*-blue-600` / `*-red-500` 等硬编码色阶，浅色主题下无法自动适配，也绕过 Token 体系。

## Goals / Non-Goals

**Goals:**
- 定义完整语义强调色 Token（明/暗两套值），保持设计语言与 `DESIGN.md` 的 primary/danger/warning/success 语义一致。
- 将 283 处硬编码调色板类迁移为语义 Token，保留 Hover/Focus/半透明/数据属性等状态。
- 修复实心按钮白字对比度与深色背景上的危险/警告文本对比度。
- 以静态扫描 + 对比度测试锁定，确保后续不回流硬编码调色板。

**Non-Goals:**
- 不改组件结构、交互逻辑或文案。
- 不迁移 `constants/colors.ts` 的用户标注色板、`FILE_ICON_COLORS` 等品牌/文件类型固定色，也不改动内联 `rgba()` 阴影光晕。
- 不重构 `theme/presets.ts` 死代码或打通 CSS 与 `theme.ts` 的全量 Token 合并（后续可单独做）。
- 不改 `button/input` 死组件的存废决策，仅把其中颜色类同步到 Token。

## Decisions

1. **新增语义 CSS 变量并映射到 `@theme inline`**
   - 文本/图标强调色：`--color-primary-text`（dark `#60A5FA` / light `#1D4ED8`）、`--color-danger`（`#F87171` / `#B91C1C`）、复用 `--color-success`、`--color-warning`、新增 `--color-violet`（`#C084FC` / `#7E22CE`）、`--color-cyan`（`#22D3EE` / `#155E75`）、`--color-teal`（`#2DD4BF` / `#115E59`）。
   - 实心按钮底色：`--color-primary-strong`（`#2563EB` / `#1D4ED8`）、`--color-danger-strong`（`#DC2626` / `#B91C1C`）、`--color-warning-strong`（`#B45309` / `#92400E`），白色文字对比度分别为 5.17 / 4.83 / 5.02（dark）与 6.70 / 6.47 / 7.09（light）。
   - 在 `@theme inline` 增加 `--color-theme-accent-strong`、`--color-theme-accent-text`、`--color-theme-danger`、`--color-theme-danger-strong`、`--color-theme-success`、`--color-theme-warning`、`--color-theme-warning-strong`、`--color-theme-info`、`--color-theme-error`、`--color-theme-violet`、`--color-theme-cyan`、`--color-theme-teal`，由 Tailwind 统一生成变体与透明度修饰。
   - 备选：在 `tailwind.config.js` 扩展调色板——该文件在 Tailwind v4 下未加载；继续手写 CSS 类——无法支持变体/透明度。均放弃。

2. **按语义映射而非一一保留旧色阶**
   - 蓝：`bg-blue-600` → `bg-theme-accent-strong`；`hover:bg-blue-500` → `hover:brightness-90`（保持白色文字 AA）；`text-blue-400` / `text-blue-600 dark:text-blue-300` → `text-theme-accent-text`；`bg-blue-500` → `bg-theme-accent`；蓝透明层 → `bg-theme-accent/10|15|20|30|50`。
   - 红：`bg-red-600` → `bg-theme-danger-strong`；红文本/Hover/边框/焦点环 → `theme-danger`；红填充点/统计条 → `theme-error`；红透明层 → `theme-danger/xx`。
   - 琥珀/黄/橙：文本、边框、焦点环、透明层 → `theme-warning`；实心按钮（清空缓存、书签保存）→ `bg-theme-warning-strong` + `hover:brightness-90`。
   - 绿：文本/点/进度条 → `theme-success`；`emerald-400` 并入 `theme-success`。
   - 灰/石板灰：文本 → `theme-muted/secondary/primary`；`bg-gray-*` → `theme-input/elevated`；`placeholder-gray-500` → `placeholder:text-theme-muted`；`ring-offset-gray-900` → `focus:ring-offset-theme-base`；`text-slate-900`（高亮黄底固定深字）→ `text-black`。
   - 紫/青/蓝绿：保留分类色语义，分别映射 `theme-violet`、`theme-cyan`、`theme-teal`。
   - 菜单悬停背景为亮蓝时补充 `hover:text-white`，避免浅色主题下 `text-theme-primary` 的深色文字落在蓝底上。

3. **测试策略**
   - 新测试 `themeTokenConvergence.test.ts` 扫描非测试源码，断言不存在数值调色板类；解析 `index.css` 的 `:root`/`[data-theme="light"]` 与新 `@theme inline` 映射，验证新增 Token 已注册且对比度达标。
   - 现有 `designSystem.test.ts` 继续防止新 `theme-*` 类未声明；构建后抽查新变体类与 `ring-offset-theme-base` 等产物。

4. **同步 DESIGN.md**
   - 在 `DESIGN.md` colors 增加 `primary-text`、`danger`、`warning-strong`、`violet`、`cyan`、`teal` 及浅色分组值，添加对应组件配方引用以避免 orphan 警告，并更新正文说明；重新运行 `@google/design.md lint` 保持 0 errors/0 warnings。

## Risks / Trade-offs

- [批量类名替换可能误改文本/边框语义或漏掉组合变体] → 用显式完整类名映射表替换而非宽泛正则；替换后扫描确认 0 残留，并运行全量单测/构建与人工抽查关键组件 diff。
- [浅色主题下部分强调色对比度不足] → 为每个新增色分别计算 4 个表面 + 白色文字对比度并写入测试；浅色值选择更深的 700/800 档。
- [Tailwind 不生成某些带 token 的变体（如 `ring-offset-theme-base`、`data-[highlighted]:bg-theme-accent-strong`、`shadow-theme-warning/20`）] → 构建后逐一检查产物 CSS；若未生成，改用等价 arbitrary value 或移除颜色阴影。
- [DESIGN.md 新 Token 造成 orphan warnings] → 为每个新增颜色在 components 中添加对应明/暗组件配方引用，并重新 lint。

## Migration Plan

1. 先写 `themeTokenConvergence.test.ts` 并运行确认失败（红）。
2. 在 `index.css` 增加语义变量与 `@theme inline` Token。
3. 运行映射脚本替换 39 个文件中的色阶类，手工补齐 7 处菜单 `hover:text-white` 与特殊组合。
4. 更新 `DESIGN.md` 并通过官方 lint；运行目标测试、全量前端测试、类型检查、lint、格式检查与构建，抽查产物 CSS。
5. 回滚简单：样式变量与类名替换可通过 git 反向应用，无数据/接口改动。
