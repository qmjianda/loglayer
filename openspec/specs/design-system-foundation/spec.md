# design-system-foundation Specification

## Purpose

为 LogLayer 前端建立可靠的语义主题工具类、满足 WCAG AA 的主题文本对比度以及正确的页面语言声明，作为后续设计系统优化的视觉基础。

## Requirements

### Requirement: 语义主题工具类在所有变体下生效

界面源码使用的主题语义颜色类名 SHALL 由统一主题 Token 生成，支持 `hover:` / `focus:` / `group-hover:` / `placeholder:` 等状态变体和 `/opacity` 透明度修饰；不得存在被引用但未定义的 `theme-*` 语义类名，也不得残留无法生成样式的变体前缀遗留自定义颜色类。

#### Scenario: 状态变体与透明度修饰

- **WHEN** 组件使用 `hover:bg-theme-hover`、`hover:text-theme-primary`、`placeholder:text-theme-muted`、`bg-theme-base/40` 等带变体或透明度修饰的主题类
- **THEN** 这些类由主题 Token 产出有效样式声明，而非静默失效

#### Scenario: 源码引用的语义类均有定义

- **WHEN** 扫描前端非测试组件源码中的所有 `bg-theme-*` / `text-theme-*` / `border-theme-*` 类名
- **THEN** 每个类名都在 `@theme inline` 主题 Token 中存在对应颜色定义（不再依赖零散的普通 CSS 类补齐）

#### Scenario: 遗留变体类完成迁移

- **WHEN** 检查源码中的状态变体自定义颜色类（如 `hover:bg-hover`、`group-hover:text-primary`、`hover:text-secondary`、`group-hover:border-muted`）
- **THEN** 均已迁移为可被主题 Token 生成的语义类，不再存在未生成的变体类

### Requirement: 主题文本与日志行号满足 WCAG AA 对比度

深色与浅色主题的核心弱化文字在三种背景表面上 SHALL 达到至少 4.5:1 对比度；浅色主题的 `primary`、`success`、`warning`、`error` 语义色作为前景文字在三种背景表面上 SHALL 达到至少 4.5:1；日志查看器行号文字在其背景上 SHALL 达到至少 4.5:1。CSS 主题变量与 `theme.ts` 导出的明暗基础 Token MUST 保持一致。

#### Scenario: 深色主题弱化文字对比度

- **WHEN** 计算深色主题 `--fg-muted` 与 `--bg-primary`、`--bg-secondary`、`--bg-elevated` 的对比度
- **THEN** 三组对比度均不低于 4.5

#### Scenario: 浅色主题弱化文字与语义色对比度

- **WHEN** 计算浅色主题 `--fg-muted` 及 `primary`/`success`/`warning`/`error` 与三种背景表面的对比度
- **THEN** 所有组对比度均不低于 4.5

#### Scenario: 日志行号对比度

- **WHEN** 计算深色与浅色日志查看器 `GUTTER_TEXT` 与各自 `BACKGROUND` 的对比度
- **THEN** 两组对比度均不低于 4.5

#### Scenario: CSS 与 TS Token 同源一致

- **WHEN** 对比 `index.css` 的深/浅主题变量与 `theme.ts` 的 `DARK_THEME` / `LIGHT_THEME` 同名字段
- **THEN** 两者取值完全一致

### Requirement: 页面语言声明与界面语言一致

`frontend/index.html` 的 `<html>` 元素 SHALL 声明 `lang="zh-CN"`，以匹配中文界面并让读屏软件使用正确发音。

#### Scenario: 文档语言

- **WHEN** 读取 `frontend/index.html`
- **THEN** `<html>` 标签的 `lang` 属性为 `zh-CN`

### Requirement: 可点击控件指针光标一致性

全局基础样式 SHALL 使未禁用的 `button` 与 `[role="button"]` 使用 `cursor: pointer`，禁用态使用 `cursor: not-allowed`；侧栏导航等可点击按钮在浏览器中的计算样式 MUST 为 pointer。

#### Scenario: 侧栏可点击按钮

- **WHEN** 用户查看侧栏“搜索/工作区/设置”等按钮
- **THEN** 浏览器计算样式 `cursor` 为 `pointer`

#### Scenario: 禁用按钮

- **WHEN** 按钮处于 disabled 或 `aria-disabled="true"`
- **THEN** 计算样式 `cursor` 为 `not-allowed`

#### Scenario: 全局基础规则契约

- **WHEN** 读取 `frontend/src/index.css`
- **THEN** 存在可点击 pointer 与禁用 not-allowed 基础规则，防止新增控件回退
