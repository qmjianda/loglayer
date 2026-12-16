# Proposal

## Why

设计系统审计发现 P0 级基础缺陷：Tailwind v4 迁移后语义主题色仍以普通 CSS 类手写，导致 99 处状态变体（`hover:` / `focus:` / `placeholder:` 等）和透明度修饰静默不生效，另有 6 个语义类名完全没有样式定义；同时深/浅主题的核心弱化文字与语义色未达到 WCAG AA 对比度，`index.html` 语言声明与中文界面不一致。需要先修复视觉基础契约，再推进字号、组件与浅色主题的后续优化。

## What Changes

- 将 `theme-*` 语义颜色接入 Tailwind v4 `@theme inline` 主题 Token，使所有状态变体、透明度修饰与缺失语义类名自动生成有效样式；迁移少量未走 Token 的遗留工具类。
- 调整深/浅主题的弱化文字色、浅色语义色与日志行号色，使核心文本组合满足 WCAG AA（4.5:1）；同步 `index.css` 与 `theme.ts` 的 Token 值。
- 将 `frontend/index.html` 的文档语言改为 `zh-CN`。
- 新增设计系统契约测试，覆盖类名解析、对比度与 Token 一致性。

## Capabilities

### New Capabilities

- `design-system-foundation`: 语义主题工具类可用性、主题文本对比度与界面语言元数据的基础视觉契约。

### Modified Capabilities

（无）

## Impact

- 前端样式：`frontend/src/index.css`、`frontend/src/theme.ts`
- 前端组件类名：`frontend/src/components/DynamicUI/InputMapper.tsx`、`frontend/src/components/SearchInput.tsx` 等
- 页面元数据：`frontend/index.html`
- 测试：新增设计系统契约单元测试
- 无后端、API、数据结构变更，无新增依赖
