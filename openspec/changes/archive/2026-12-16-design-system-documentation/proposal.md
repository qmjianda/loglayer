# Proposal

## Why

前三步设计系统优化已完成主题 Token 接入、WCAG AA 对比度、字号下限与模态面板可访问性统一，但规范仍分散在 `frontend/src/index.css`、`frontend/src/theme.ts` 与组件实现中，缺少 agent 可直接读取的单一事实来源。需要新增根级 `DESIGN.md`，按 Google DESIGN.md 格式固化最终 Token、排版、布局、组件与弹窗规范，并用官方 CLI 校验。

## What Changes

- 新增仓库根目录 `DESIGN.md`：YAML front matter 定义明暗主题颜色、排版、圆角、间距、动效与组件 Token；正文按规范顺序编写 Overview / Colors / Typography / Layout / Elevation & Depth / Shapes / Motion & Micro-interaction / Voice & Content Strategy / Components / Do's and Don'ts。
- 使用 `npx @google/design.md lint DESIGN.md` 校验结构、Token 引用与组件对比度，修正所有 error（并尽量清零 warning/info）。
- 纯文档变更，不修改运行时样式、组件行为、依赖或接口。

## Capabilities

### New Capabilities

<!-- 纯文档与规范固化，无产品行为变化，.openspec.yaml skip_specs=true。 -->

### Modified Capabilities

（无）

## Impact

- 文档：新增 `DESIGN.md`
- 不影响后端、API、前端运行时与测试；不新增 npm 依赖（仅通过 `npx` 临时运行校验 CLI）
