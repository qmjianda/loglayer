---
version: alpha
name: LogLayer
description: A dense, keyboard-first local log analysis workbench with a dark-first developer-tool aesthetic, calm surface stacking, and an accessible light theme.

colors:
  background: "#0D0D0D"
  surface: "#1E1E1E"
  surface-container: "#252526"
  surface-container-high: "#2D2D2D"
  surface-container-highest: "#3C3C3C"
  surface-container-hover: "#2A2D2E"
  surface-container-active: "#37373D"
  outline: "#444444"
  outline-variant: "#333333"
  on-surface: "#E5E5E5"
  on-surface-variant: "#A1A1A1"
  on-surface-muted: "#8F969F"
  primary: "#3B82F6"
  primary-strong: "#2563EB"
  primary-text: "#60A5FA"
  on-primary: "#FFFFFF"
  danger: "#F87171"
  danger-strong: "#DC2626"
  success: "#22C55E"
  warning: "#F59E0B"
  warning-strong: "#B45309"
  error: "#EF4444"
  info: "#3B82F6"
  violet: "#C084FC"
  cyan: "#22D3EE"
  teal: "#2DD4BF"
  log-highlight: "rgba(34, 211, 238, 0.15)"
  log-text: "#D4D4D4"
  log-gutter: "#8A8A8A"
  log-search: "#FACC15"
  log-bookmark: "#FBBF24"
  log-fold-context-bg: "#181B20"
  log-fold-context-text: "#9AA3AE"
  log-fold-placeholder-bg: "#16181D"
  log-fold-placeholder-text: "#A1A1A1"
  log-fold-control: "#9AA3AE"
  log-fold-badge-bg: "#242A33"
  log-fold-badge-text: "#D4D4D4"
  light:
    background: "#F8FAFC"
    surface: "#FFFFFF"
    surface-container: "#F1F5F9"
    surface-container-high: "#E2E8F0"
    outline: "#CBD5E1"
    outline-variant: "#E2E8F0"
    on-surface: "#0F172A"
    on-surface-variant: "#334155"
    on-surface-muted: "#526074"
    primary: "#1D4ED8"
    primary-strong: "#1D4ED8"
    primary-text: "#1D4ED8"
    danger: "#B91C1C"
    danger-strong: "#B91C1C"
    success: "#166534"
    warning: "#92400E"
    warning-strong: "#92400E"
    error: "#B91C1C"
    info: "#1D4ED8"
    violet: "#7E22CE"
    cyan: "#155E75"
    teal: "#115E59"
    log-fold-context-bg: "#F1F5F9"
    log-fold-context-text: "#475569"
    log-fold-placeholder-bg: "#EEF2F7"
    log-fold-placeholder-text: "#334155"
    log-fold-control: "#526074"
    log-fold-badge-bg: "#E2E8F0"
    log-fold-badge-text: "#0F172A"

typography:
  ui-micro:
    fontFamily: system-ui
    fontSize: 11px
    fontWeight: 500
    lineHeight: 1.35
  ui-label:
    fontFamily: system-ui
    fontSize: 12px
    fontWeight: 500
    lineHeight: 1.4
  ui-title:
    fontFamily: system-ui
    fontSize: 14px
    fontWeight: 600
    lineHeight: 1.4
  ui-body:
    fontFamily: system-ui
    fontSize: 14px
    fontWeight: 400
    lineHeight: 1.45
  log-body:
    fontFamily: JetBrains Mono
    fontSize: 12px
    fontWeight: 400
    lineHeight: 20px
  log-caption:
    fontFamily: JetBrains Mono
    fontSize: 12px
    fontWeight: 400
    lineHeight: 20px

rounded:
  sm: 4px
  md: 6px
  lg: 8px
  full: 9999px

spacing:
  xs: 4px
  sm: 8px
  md: 12px
  lg: 16px
  xl: 24px
  2xl: 32px
  3xl: 48px

motion:
  fast:
    duration: 150ms
    delay: 0ms
    timingFunction: ease
  normal:
    duration: 250ms
    delay: 0ms
    timingFunction: ease

components:
  app-shell:
    backgroundColor: "{colors.background}"
    textColor: "{colors.on-surface}"
    typography: "{typography.ui-body}"
  topbar:
    backgroundColor: "{colors.surface-container}"
    textColor: "{colors.on-surface}"
    height: 36px
  statusbar:
    backgroundColor: "{colors.surface-container-high}"
    textColor: "{colors.on-surface-variant}"
    typography: "{typography.ui-label}"
    height: 24px
  button-primary:
    backgroundColor: "{colors.primary-strong}"
    textColor: "{colors.on-primary}"
    typography: "{typography.ui-label}"
    rounded: "{rounded.sm}"
    padding: "{spacing.sm}"
  button-primary-hover:
    backgroundColor: "{colors.primary}"
  button-ghost:
    backgroundColor: "{colors.surface-container}"
    textColor: "{colors.on-surface-variant}"
    typography: "{typography.ui-label}"
    rounded: "{rounded.sm}"
    padding: "{spacing.sm}"
  button-ghost-hover:
    backgroundColor: "{colors.surface-container-hover}"
  button-danger:
    backgroundColor: "{colors.danger-strong}"
    textColor: "{colors.on-primary}"
    typography: "{typography.ui-label}"
    rounded: "{rounded.sm}"
    padding: "{spacing.sm}"
  input-field:
    backgroundColor: "{colors.surface-container-highest}"
    textColor: "{colors.on-surface}"
    typography: "{typography.ui-label}"
    rounded: "{rounded.sm}"
    padding: "{spacing.sm}"
  panel:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.on-surface}"
    typography: "{typography.ui-body}"
    rounded: "{rounded.lg}"
    padding: "{spacing.md}"
  panel-elevated:
    backgroundColor: "{colors.surface-container-high}"
    textColor: "{colors.on-surface-variant}"
    rounded: "{rounded.lg}"
    padding: "{spacing.lg}"
  dialog:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.on-surface}"
    typography: "{typography.ui-title}"
    rounded: "{rounded.lg}"
    padding: "{spacing.lg}"
    width: 720px
  toast:
    backgroundColor: "{colors.surface-container-high}"
    textColor: "{colors.on-surface}"
    typography: "{typography.ui-label}"
    rounded: "{rounded.md}"
    padding: "{spacing.md}"
  metadata-text:
    backgroundColor: "{colors.surface-container}"
    textColor: "{colors.on-surface-muted}"
    typography: "{typography.ui-micro}"
  badge:
    backgroundColor: "{colors.surface-container}"
    textColor: "{colors.on-surface-muted}"
    typography: "{typography.ui-micro}"
    rounded: "{rounded.sm}"
    padding: "{spacing.xs}"
  file-tree-active:
    backgroundColor: "{colors.surface-container-active}"
    textColor: "{colors.on-surface}"
    rounded: "{rounded.sm}"
  divider:
    backgroundColor: "{colors.outline}"
  divider-subtle:
    backgroundColor: "{colors.outline-variant}"
  log-viewport:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.log-text}"
    typography: "{typography.log-body}"
  log-gutter:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.log-gutter}"
    typography: "{typography.log-caption}"
  log-line-highlight:
    backgroundColor: "{colors.log-highlight}"
  log-search-mark:
    backgroundColor: "{colors.background}"
    textColor: "{colors.log-search}"
    typography: "{typography.log-body}"
  log-bookmark-indicator:
    backgroundColor: "{colors.background}"
    textColor: "{colors.log-bookmark}"
  log-fold-context:
    backgroundColor: "{colors.log-fold-context-bg}"
    textColor: "{colors.log-fold-context-text}"
    typography: "{typography.log-body}"
  log-fold-placeholder:
    backgroundColor: "{colors.log-fold-placeholder-bg}"
    textColor: "{colors.log-fold-placeholder-text}"
    typography: "{typography.log-caption}"
  log-fold-control:
    backgroundColor: "{colors.log-fold-context-bg}"
    textColor: "{colors.log-fold-control}"
    rounded: "{rounded.sm}"
  log-fold-badge:
    backgroundColor: "{colors.log-fold-badge-bg}"
    textColor: "{colors.log-fold-badge-text}"
    typography: "{typography.log-caption}"
    rounded: "{rounded.sm}"
  command-item-selected:
    backgroundColor: "{colors.primary-strong}"
    textColor: "{colors.on-primary}"
    typography: "{typography.ui-body}"
    rounded: "{rounded.sm}"
  status-success:
    backgroundColor: "{colors.background}"
    textColor: "{colors.success}"
    typography: "{typography.ui-micro}"
  status-warning:
    backgroundColor: "{colors.background}"
    textColor: "{colors.warning}"
    typography: "{typography.ui-micro}"
  status-error:
    backgroundColor: "{colors.background}"
    textColor: "{colors.error}"
    typography: "{typography.ui-micro}"
  status-info:
    backgroundColor: "{colors.background}"
    textColor: "{colors.info}"
    typography: "{typography.ui-micro}"
  status-dot:
    backgroundColor: "{colors.success}"
    rounded: "{rounded.full}"
    width: 8px
    height: 8px
  canvas-light:
    backgroundColor: "{colors.light.background}"
    textColor: "{colors.light.on-surface}"
    typography: "{typography.ui-body}"
  panel-light:
    backgroundColor: "{colors.light.surface}"
    textColor: "{colors.light.on-surface-variant}"
    rounded: "{rounded.lg}"
    padding: "{spacing.md}"
  panel-muted-light:
    backgroundColor: "{colors.light.surface-container}"
    textColor: "{colors.light.on-surface-muted}"
    typography: "{typography.ui-micro}"
  panel-elevated-light:
    backgroundColor: "{colors.light.surface-container-high}"
    textColor: "{colors.light.on-surface}"
    rounded: "{rounded.lg}"
    padding: "{spacing.md}"
  input-field-light:
    backgroundColor: "{colors.light.surface-container}"
    textColor: "{colors.light.on-surface}"
    typography: "{typography.ui-label}"
    rounded: "{rounded.sm}"
    padding: "{spacing.sm}"
  divider-light:
    backgroundColor: "{colors.light.outline}"
  divider-subtle-light:
    backgroundColor: "{colors.light.outline-variant}"
  button-primary-light:
    backgroundColor: "{colors.light.primary-strong}"
    textColor: "{colors.on-primary}"
    typography: "{typography.ui-label}"
    rounded: "{rounded.sm}"
    padding: "{spacing.sm}"
  button-primary-hover-light:
    backgroundColor: "{colors.light.primary}"
  button-danger-light:
    backgroundColor: "{colors.light.danger-strong}"
    textColor: "{colors.on-primary}"
    typography: "{typography.ui-label}"
    rounded: "{rounded.sm}"
    padding: "{spacing.sm}"
  button-warning:
    backgroundColor: "{colors.warning-strong}"
    textColor: "{colors.on-primary}"
    typography: "{typography.ui-label}"
    rounded: "{rounded.sm}"
    padding: "{spacing.sm}"
  button-warning-light:
    backgroundColor: "{colors.light.warning-strong}"
    textColor: "{colors.on-primary}"
    typography: "{typography.ui-label}"
    rounded: "{rounded.sm}"
    padding: "{spacing.sm}"
  accent-text:
    backgroundColor: "{colors.background}"
    textColor: "{colors.primary-text}"
    typography: "{typography.ui-label}"
  accent-text-light:
    backgroundColor: "{colors.light.background}"
    textColor: "{colors.light.primary-text}"
    typography: "{typography.ui-label}"
  danger-text:
    backgroundColor: "{colors.background}"
    textColor: "{colors.danger}"
    typography: "{typography.ui-label}"
  danger-text-light:
    backgroundColor: "{colors.light.background}"
    textColor: "{colors.light.danger}"
    typography: "{typography.ui-label}"
  category-violet:
    backgroundColor: "{colors.background}"
    textColor: "{colors.violet}"
    typography: "{typography.ui-label}"
  category-violet-light:
    backgroundColor: "{colors.light.background}"
    textColor: "{colors.light.violet}"
    typography: "{typography.ui-label}"
  category-cyan:
    backgroundColor: "{colors.background}"
    textColor: "{colors.cyan}"
    typography: "{typography.ui-label}"
  category-cyan-light:
    backgroundColor: "{colors.light.background}"
    textColor: "{colors.light.cyan}"
    typography: "{typography.ui-label}"
  category-teal:
    backgroundColor: "{colors.background}"
    textColor: "{colors.teal}"
    typography: "{typography.ui-label}"
  category-teal-light:
    backgroundColor: "{colors.light.background}"
    textColor: "{colors.light.teal}"
    typography: "{typography.ui-label}"
  status-success-light:
    backgroundColor: "{colors.light.background}"
    textColor: "{colors.light.success}"
    typography: "{typography.ui-micro}"
  status-warning-light:
    backgroundColor: "{colors.light.background}"
    textColor: "{colors.light.warning}"
    typography: "{typography.ui-micro}"
  status-error-light:
    backgroundColor: "{colors.light.background}"
    textColor: "{colors.light.error}"
    typography: "{typography.ui-micro}"
  status-info-light:
    backgroundColor: "{colors.light.background}"
    textColor: "{colors.light.info}"
    typography: "{typography.ui-micro}"
---

## Overview

LogLayer 是一个**高密度、键盘优先的本地日志分析工作台**。视觉气质是「安静的 Obsidian 工作台」：深色底接近黑曜石，面板以冷灰表面叠层，信号蓝只用于主操作、焦点与选中态；没有装饰性渐变或大面积高光，界面退后一步，让日志内容成为主角。

产品面向开发工程师、运维与 SRE。界面需要在长时间排障中保持低疲劳：层次主要靠表面色阶与 1px 边界建立，控件密度高但可读，中文与等宽日志都有清晰字形。浅色主题提供 Paper-white 的明亮工作环境，语义色加深以保证可读性。

## Colors

深色主题以黑曜石中性色为底，信号蓝驱动交互，语义色只在状态与日志级别中使用。

- **Background (#0D0D0D):** Obsidian Canvas——最底层画布，用于应用外壳与高对比状态文字背景。
- **Surface (#1E1E1E):** Graphite Panel——侧栏、日志视口、对话框与菜单的主体表面。
- **Surface Container (#252526):** 顶栏与分组容器的下一层表面，用于次级按钮、徽标与元信息底。
- **Surface Container High (#2D2D2D):** 状态栏、浮层内容与 Toast 的抬升表面。
- **Surface Container Highest (#3C3C3C):** 输入框底色，让可编辑区域从面板中明确分离。
- **Outline (#444444) / Outline Variant (#333333):** 结构边界与弱分隔线；不使用粗重投影来切分区域。
- **On Surface (#E5E5E5) / On Surface Variant (#A1A1A1) / On Surface Muted (#8F969F):** 三级文本。`On Surface Muted` 已提亮到在三种深色背景上都保持至少 4.5:1 对比度。
- **Primary (#3B82F6) / Primary Strong (#2563EB) / Primary Text (#60A5FA):** 信号蓝。`Primary` 用于焦点、边框与半透明强调层；`Primary Strong` 用于蓝底白字的实心主按钮（对比度 5.17:1）；`Primary Text` 用于深色表面上的蓝色文本/图标，保证在抬升面板上仍 >= 4.5:1。
- **On Primary (#FFFFFF):** 实心主按钮、危险按钮与警告按钮的文字色。
- **Danger (#F87171) / Danger Strong (#DC2626):** 危险/错误交互色。`Danger` 用于删除与错误文本、Hover、边框与焦点环；`Danger Strong` 用于破坏性实心按钮底色。
- **Success (#22C55E) / Warning (#F59E0B) / Warning Strong (#B45309) / Error (#EF4444) / Info (#3B82F6):** 日志级别与系统状态语义色；`Warning Strong` 用于警告类实心按钮（对比度 5.02:1），避免白字落在浅琥珀上。
- **Violet (#C084FC) / Cyan (#22D3EE) / Teal (#2DD4BF):** 引导卡片、图层类型与调试字段的辅助分类色；只用于小面积图标/标签，不驱动主交互。
- **Log Highlight (rgba(34, 211, 238, 0.15)):** 当前行/命中行的半透明青色叠层。
- **Log Text (#D4D4D4) / Log Gutter (#8A8A8A):** 日志正文与行号；行号在 `#1E1E1E` 上为 4.83:1，保持弱化但可读。
- **Log Search (#FACC15) / Log Bookmark (#FBBF24):** 搜索命中的琥珀黄与书签标记的暖金色。

浅色主题（`colors.light`）采用 Paper-white 中性色：`#F8FAFC` 画布、`#FFFFFF` 表面、`#F1F5F9` / `#E2E8F0` 分层、`#0F172A` / `#334155` / `#526074` 三级文字；语义色加深为 `primary/info/primary-strong/primary-text #1D4ED8`、`success #166534`、`warning/warning-strong #92400E`、`error/danger/danger-strong #B91C1C`，辅助分类色加深为 `violet #7E22CE`、`cyan #155E75`、`teal #115E59`，在浅色背景上均满足 4.5:1。运行时 Token 定义见 `@frontend/src/index.css` 与 `@frontend/src/theme.ts`；组件不得使用 `bg-blue-600`、`text-red-500` 等数值调色板类。

## Typography

界面使用**系统 UI 无衬线**作为主字体，并优先覆盖拉丁字符、回退到中文系统字形：`-apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, "PingFang SC", "Hiragino Sans GB", "Microsoft YaHei", "Noto Sans SC", Helvetica, Arial, sans-serif`。日志区域固定使用 **JetBrains Mono** 等宽字体栈，以保证列对齐与字符宽度计算。

- **UI Micro (11px / 500):** 徽标、快捷键提示、日志元信息等微标签的**最小字号**；界面不得出现小于 11px 的硬编码文字。
- **UI Label (12px / 500):** 按钮、输入框、状态栏与紧凑控件文字。
- **UI Title (14px / 600):** 对话框与面板标题。
- **UI Body (14px / 400):** 常规说明文字与列表正文。
- **Log Body / Log Caption (12px / 400, 行高 20px):** 日志正文与行号；默认 12px，用户可在设置中将日志字号调整为 10–24px、行高 14–40px，长行使用虚拟滚动。

中文标签避免依赖大写与过度字距；数字与快捷键可使用等宽字形。层级通过字号、字重与三级文本色共同表达，不用全大写加重来制造噪音。

## Layout

布局是**全视口固定工作台**：顶部 36px 顶栏 + 左侧 48px 图标栏与可调宽侧栏（200–600px）+ 中央 Dockview 分屏日志区 + 右侧可调宽检视台（200–480px）+ 底部 24px 状态栏。各区块之间用 1px 分隔线与 4px 间隔栅格建立秩序。

- **4px 基础栅格：** 4 / 8 / 12 / 16 / 24 / 32 / 48px 的间距阶梯；面板内边距通常 12–16px，紧凑工具条使用 4–8px。
- **内容优先：** 侧栏与检视台可折叠；窄屏（<768px）下侧栏与检视台变为绝对定位抽屉，保留主日志区完整宽度。
- **滚动边界：** 日志视口内部虚拟滚动，侧栏/检视台独立滚动；键盘焦点在面板内闭环（模态时），不产生嵌套页面滚动。
- 表格与日志行使用紧凑单行布局，不靠大面积留白；间隙不足时用表面色阶和分隔线替代增加边框层级。

## Elevation & Depth

深色主题采用**表面叠层 + 1px 描边**而非重阴影：

1. **Base：** `background #0D0D0D` 承载应用框架与日志背景。
2. **Panel：** `surface #1E1E1E` 形成侧栏、日志视口、对话框主体。
3. **Raised：** `surface-container #252526` / `surface-container-high #2D2D2D` 用于顶栏、状态栏、浮层与 Toast。
4. **Overlay：** 模态与弹层使用半透明黑色遮罩（`bg-black/50`）与柔和阴影 `shadow-2xl`；浮层仍保留 1px `outline` 边框以便在深色中识别边界。

日志高亮使用透明度叠层（`log-highlight` 15% 青色、书签 8% 暖金色）而不是改变整行背景色，避免破坏文本对比度。浅色主题可适当使用柔和阴影，但边界仍以 `outline` 1px 描边为准。

## Shapes

形状语言是**克制的技术直角**：

- **Controls (4px):** 按钮、输入框、徽标、选中项使用 `rounded.sm` (4px)，保持工具化与紧凑感。
- **Containers / Overlays (6–8px):** Toast 使用 `rounded.md` (6px)，面板与对话框使用 `rounded.lg` (8px)。
- **Pills (9999px):** 仅用于状态点、圆形图标按钮等小圆形/胶囊元素，不用于普通文本按钮。

避免使用大圆角卡片；高密度界面需要稳定、可预测的矩形网格。

## Motion & Micro-interaction

- **Fast (150ms ease):** Hover、Focus、按钮颜色与背景切换。
- **Normal (250ms ease):** 主题切换、面板展开与颜色过渡。
- **Reduced Motion：** 全局遵循 `prefers-reduced-motion: reduce`，动画与过渡缩短至 0.01ms。
- **Focus Visible：** 全局 `focus-visible` 使用 2px 信号蓝轮廓与 1–2px 偏移；输入控件聚焦时同步改变边框与焦点环。
- **Hover 反馈：** 主题色类通过 `@theme inline` 支持 `hover:` / `focus:` / `group-hover:` / `placeholder:` 等变体；不使用无法生成样式的普通 CSS 类模拟状态。
- **Modal 微交互：** Radix Dialog 负责焦点陷阱与进入/退出；打开时焦点进入对话框（搜索类面板直接进入输入框），Escape/遮罩/关闭按钮退出，关闭后焦点归还触发元素。

## Voice & Content Strategy

界面文案使用**简洁、技术准确的中文**，配合开发者熟悉的英文术语与快捷键符号：

- 操作使用动词短语：`打开文件`、`浏览并打开 (Open)`、`清空缓存`、`重置`、`保存`。
- 状态使用现在时短句：`就绪`、`索引中...`、`搜索中...`、`监视中`、`新内容可用`、`暂无法更新`。
- 错误与校验信息说明原因与下一步：`虚拟滚动暂不支持可变行高，当前不可用`，避免只显示代码或空泛的“失败”。
- 快捷键提示统一通过 `formatShortcut('Mod+Shift+P')` 生成，macOS 显示 Command 符号，Windows/Linux 显示 Ctrl；不手写平台差异。
- 图标不单独承担唯一含义，图标按钮必须提供 `aria-label` 或可见文字；不使用 emoji 作为界面图标。

## Components

- **Buttons:** 主按钮使用 `button-primary`（`primary-strong #2563EB` 底 + 白字 + 4px 圆角 + `spacing.sm` 内边距），次按钮使用透明/表面底 + `on-surface-variant` 文字；危险操作使用 `button-danger`（`danger-strong #DC2626` + 白字）；警告类实心操作使用 `button-warning`（`warning-strong #B45309` + 白字）。实心按钮 Hover 使用 `brightness-90` 变暗以保持白字对比度。图标按钮使用 32–40px 命中区并提供可访问名称。
- **Inputs & Search:** 文本输入使用 `input-field`（`surface-container-highest #3C3C3C` 底、`outline` 1px 边框、4px 圆角）；占位符使用 `on-surface-muted`；聚焦态使用 `primary` 边框与焦点环。搜索/命令输入支持 `search` 配置开关（大小写、全字、正则），打开时自动聚焦。
- **Panels & Surfaces:** 侧栏、检视台、日志区使用 `panel`（`surface` + `outline-variant` 分隔线 + 8px 圆角容器），抬升块使用 `panel-elevated`。不嵌套多层阴影，靠色阶区分层级。
- **Dialogs (Radix Dialog):** 设置、键盘快捷键、命令面板、诊断浮层统一使用 Radix Dialog：`role="dialog"`、`aria-modal="true"`、`Dialog.Title` 提供名称、`Dialog.Description` 提供描述；焦点陷阱开启，`Escape`/遮罩/关闭按钮关闭；键盘快捷键与命令面板打开即聚焦搜索框，关闭后通过 `useDialogFocusReturn` 归还焦点到触发元素（实现见 `@frontend/src/hooks/useDialogFocusReturn.ts`）。图标按钮关闭时保留 `aria-label="关闭设置"` / `"关闭快捷键面板"` 等名称。
- **Command Palette:** 命令项按类别分组，选中项使用 `command-item-selected`（`primary-strong #2563EB` + 白字），Hover 项使用 `bg-theme-accent-strong` 并切换 `hover:text-white`，支持 `↑/↓` 导航、`Enter` 执行、`Esc` 关闭；禁用命令保持可见但不可执行。
- **Accent & Category Text:** 深色背景上的蓝色文本/图标使用 `text-theme-accent-text`（`primary-text`），红色文本使用 `text-theme-danger`；分类图标与引导卡片使用 `text-theme-violet` / `text-theme-cyan` / `text-theme-teal`，并在浅色主题自动切到加深色值。
- **Log Viewer:** 日志正文使用 `log-body` 等宽字体与 `log-text #D4D4D4`，行号使用 `log-gutter #8A8A8A` 并右对齐；当前行使用 `log-line-highlight` 透明青色叠层；搜索结果使用 `log-search` 琥珀黄，书签使用 `log-bookmark` 暖金与 8% 背景叠层。虚拟滚动保持每行固定高度。
- **Log Viewer Folding（折叠隐藏段）:** 被过滤的连续行默认折叠到上一行可见日志。可见行 gutter 折叠列提供 20px 命中区的 `▸`/`▾` 图标按钮（`log-fold-control`，透明底、4px 圆角、hover 显示中性叠层、focus-visible 信号蓝轮廓），行末附加紧凑 `⋯` 徽标按钮（`log-fold-badge`，17px 高、4px 圆角、1px `outline-variant` 边界）；折叠控件只显示图标/符号，隐藏行数与物理范围只放在 `title`/`aria-label`，不显示 emoji。文件开头或全部隐藏的隐藏段使用一条紧凑占位行（`log-fold-placeholder` 表面、`⋯` 指示、gutter 显示起始物理行号），不套用真实日志行节点。展开的隐藏行使用 `log-fold-context` 淡化表面与文字（`log-fold-context-bg` / `log-fold-context-text`），保留物理行号、虚拟行号留空，支持选择、复制、右键、书签与本地搜索高亮；上下文文字与控件在深浅主题及主题预设中均达到 WCAG AA 对比度（≥4.5:1）。日志区域的高密度 20px 行高是图标按钮命中区的最小例外，仍须保证 20×20px 可点击区域与键盘可达性。
- **Status Bar / Metadata:** 状态栏 24px 高、`statusbar` 表面与 12px 文字；日志级别统计与状态点使用 `status-success/warning/error/info`，状态点使用 `rounded.full` 与 8px 尺寸。
- **Light Theme Recipes:** 浅色主题通过 `canvas-light`、`panel-light`、`panel-muted-light`、`panel-elevated-light`、`input-field-light`、`button-primary-light`、`status-*-light` 等配方与 `colors.light.*` Token 保持一致；切换 `data-theme="light"` 时 CSS 变量实时覆盖，不需要重新构建。

## Do's and Don'ts

### Do

- **Do** 使用语义 Token 与 `theme-*` 类（如 `bg-theme-surface`、`text-theme-muted`、`hover:bg-theme-hover`），让明暗主题自动响应。
- **Do** 保持正文清晰：中文界面最小字号 11px，微标签用 11px，按钮/输入/状态条用 12px，标题用 14px/600。
- **Do** 用表面色阶、1px 描边与克制的 4/6/8px 圆角建立层级；深色主题优先结构而非重阴影。
- **Do** 保持日志内容为视觉主角：工具条与侧栏使用低饱和中性色，信号蓝只用于可交互/选中/焦点。
- **Do** 折叠/展开隐藏日志行时沿用 `log-fold-*` 语义 Token：折叠控制挂在上一条可见日志行，文件开头保留紧凑 `⋯` 占位，展开上下文行淡化并保留物理行号；可见行虚拟序号不随展开变化。
- **Do** 所有模态使用 Radix Dialog 语义与焦点管理，关闭后归还焦点；图标按钮必须有 `aria-label`。
- **Do** 尊重 `prefers-reduced-motion`，过渡保持在 150–250ms。

### Don't

- **Don't** 使用任何硬编码 Tailwind 数值调色板类（如 `bg-blue-600`、`text-red-500`、`border-gray-600`、`bg-amber-500`）替代语义 Token；所有状态、透明度与明暗主题适配必须走 `theme-*` 语义类。
- **Don't** 使用小于 11px 的硬编码字号，或依赖 `uppercase` + `tracking-wider` 强撑中文标签层级。
- **Don't** 为普通按钮使用大圆角/胶囊形状，也不要堆叠多层阴影或渐变装饰。
- **Don't** 手写 `window` Escape 监听或自研焦点陷阱来替代 Radix Dialog。
- **Don't** 用 emoji 作为图标；不要只靠颜色区分状态，需同时提供文字或形状线索。
- **Don't** 在日志热路径中加入无开关的调试输出或高频布局重排；渲染必须虚拟化、行高固定。
