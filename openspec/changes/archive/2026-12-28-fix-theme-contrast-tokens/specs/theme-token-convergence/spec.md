## ADDED Requirements

### Requirement: 交互表面与自定义组件调色板满足 WCAG AA

深色与浅色主题的弱化文字 `--fg-muted` 在基础表面（`--bg-primary`、`--bg-secondary`、`--bg-elevated`）以及交互表面（`--input-bg`、`--hover-bg`、`--active-bg`）上 MUST 达到至少 4.5:1 对比度。自定义 CSS 组件（例如 RemotePathPicker） MUST 通过 `var(...)` 复用全局语义主题变量，MUST NOT 自建第二套明暗十六进制调色板；其主文本、次要/占位文本、链接、错误提示、主按钮文字与选中行文字在深/浅主题对应背景上 MUST 达到至少 4.5:1。

#### Scenario: 弱化文字在交互表面达到 AA

- **WHEN** 计算深色与浅色主题的 `--fg-muted` 对 `--input-bg`、`--hover-bg`、`--active-bg` 的对比度
- **THEN** 每组对比度均不低于 4.5

#### Scenario: RemotePathPicker 明暗主题各状态可读

- **WHEN** 在深色或浅色主题下打开 RemotePathPicker 并渲染输入框占位、面包屑、主按钮、普通列表项与 `data-selected="true"` 选中行
- **THEN** 主文本、次要文本、路径/大小元数据、链接与错误提示对其实际背景的对比度均不低于 4.5
- **AND** 选中行路径、大小、图标与主按钮文字使用 `--rpp-on-accent`，主按钮底色使用 `--rpp-accent-bg`

#### Scenario: 自定义 CSS 不硬编码文本背景色

- **WHEN** 扫描 `RemotePathPicker.css` 的 `color` / `background` / `background-color` 声明
- **THEN** 不存在直接写死的十六进制颜色值

### Requirement: 非测试源码禁止任意内联 hex 颜色类

前端非测试 `.ts/.tsx` 源码 SHALL NOT 使用任意内联十六进制颜色工具类（如 `text-[#facc15]`、`bg-[#...]`、`border-[#...]` 及其变体形式）；文件类型徽标等装饰性文本图标 MUST 使用 `theme-*` 语义 Token，并对读屏隐藏 (`aria-hidden="true"`)。

#### Scenario: 扫描源码无任意内联 hex 颜色类

- **WHEN** 扫描 `frontend/src` 非测试 `.ts/.tsx` 中匹配 `(bg|text|border|ring|fill|stroke)-[#hex]` 形式的类
- **THEN** 匹配数量为 0

#### Scenario: 文件树类型徽标使用语义色且不干扰读屏

- **WHEN** 文件树渲染 JSON/JS/TS 等文件类型文字徽标
- **THEN** 徽标颜色来自已通过双主题 AA 对比度的 `theme-*` 语义色类
- **AND** 徽标容器带 `aria-hidden="true"`，读屏只朗读文件名
