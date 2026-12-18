# theme-token-convergence Specification

## Purpose

确保 LogLayer 前端所有界面颜色通过语义主题 Token 表达，能在明暗主题间自动切换并保持可读的 WCAG AA 对比度，同时保留 Hover/Focus/透明度等状态能力。

## Requirements

### Requirement: 非测试前端源码不得使用硬编码数值调色板类

前端非测试 `.ts/.tsx` 源码 SHALL NOT 使用带数值色阶的 Tailwind 调色板工具类（如 `bg-blue-600`、`text-red-500`、`border-gray-600`、`ring-amber-500`、`text-gray-400` 及其带 `hover:` / `focus-visible:` / `data-[highlighted]:` 等前缀或 `/opacity` 修饰的形式）。所有颜色 SHALL 使用 `theme-*` 语义 Token、基础 `white/black/transparent` 或内联动态颜色值。

#### Scenario: 扫描源码无硬编码调色板类

- **WHEN** 扫描 `frontend/src` 非测试 `.ts/.tsx` 中匹配 `(bg|text|border|ring|fill|stroke|accent|shadow|outline|placeholder)-(palette)-(50..950)` 的类
- **THEN** 匹配数量为 0

#### Scenario: 菜单悬停态在明暗主题均清晰

- **WHEN** 命令面板、日志右键菜单与图层添加菜单项处于悬停/高亮状态
- **THEN** 背景使用 `bg-theme-accent-strong`，文字为白色或对应 `on-accent` 语义（不再依赖 `text-theme-primary` 在蓝底上保持深色）

### Requirement: 新增语义强调色在明暗主题满足 WCAG AA

新增的语义色 Token SHALL 同时提供深色与浅色值：文本/图标用强调色 `primary-text`、`danger`、`warning`、`success`、`violet`、`cyan`、`teal` 在对应主题的 `background`、`surface`、`surface-container-high` 背景上 MUST 达到至少 4.5:1；实心按钮底色 `primary-strong`、`danger-strong`、`warning-strong` 与白色文字 MUST 达到至少 4.5:1。

#### Scenario: 明暗主题文本强调色对比度

- **WHEN** 计算深色与浅色主题下 `--color-primary-text`、`--color-danger`、`--color-warning`、`--color-success`、`--color-violet`、`--color-cyan`、`--color-teal` 对主题背景的对比度
- **THEN** 每组对比度均不低于 4.5

#### Scenario: 实心按钮底色与白字对比度

- **WHEN** 计算深色与浅色主题下 `--color-primary-strong`、`--color-danger-strong`、`--color-warning-strong` 与 `#FFFFFF` 的对比度
- **THEN** 每组对比度均不低于 4.5

#### Scenario: 语义 Token 在 Tailwind 变体中可用

- **WHEN** 组件使用 `hover:bg-theme-accent-strong`、`focus-visible:ring-theme-accent`、`border-theme-danger/40`、`data-[highlighted]:bg-theme-accent-strong`、`accent-theme-accent` 等类
- **THEN** 构建产物 CSS 中生成对应的有效样式声明

### Requirement: 调试性能指示器与书签行 hover 使用语义主题 token

调试模式下的性能指示器 SHALL 使用语义主题 token 呈现容器背景、边框、分隔与数值颜色，MUST NOT 使用硬编码白色透明度类（如 `bg-white/*`、`text-white/*`、`border-white/*`），确保在明暗主题的日志背景上均可读；涉及正常/低 FPS、正常/高内存的状态颜色 MUST 使用语义成功/危险色。书签列表行 hover 背景 SHALL 使用主题 hover 变量而非硬编码白色透明度。

#### Scenario: 浅色主题下调试性能指示器可读

- **WHEN** 用户在浅色主题启用调试模式并查看日志视图右下角性能指示器
- **THEN** 指示器容器使用主题 elevated 背景与 subtle 边框，数值文本使用主题 secondary 文本色
- **AND** 容器与数值不包含任何 `*-white/*` 硬编码类
- **AND** FPS、内存 MB、缓存计数仍正确展示

#### Scenario: 低帧率/高内存状态保持语义危险色

- **WHEN** 指标 `isLowFps` 或 `isHighMemory` 为 true
- **THEN** 对应数值使用 `text-theme-danger`，正常状态使用主题成功/次要文本色

#### Scenario: 书签行 hover 在明暗主题均有反馈

- **WHEN** 用户在浅色或深色主题 hover 书签列表行
- **THEN** 行背景使用主题 hover 色，而非不可见的白色半透明叠加
