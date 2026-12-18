# Design

## Context

项目通过 `@theme inline` 将 `bg-theme-*`/`text-theme-*`/`border-theme-*` 映射到 `:root` 与 `[data-theme="light"]` 变量，既有主题测试要求无硬编码调色板类并保证语义色对比度；性能指示器早于浅色主题收敛，残留固定白色透明度类，浅色主题下底色与文字都接近白色。

## Decisions

- 容器使用 `bg-theme-elevated/90` + `border border-theme-subtle` + `shadow-sm`，在明暗两套 `--bg-elevated` 上都有清晰边界与可读对比。
- 正常数值使用 `text-theme-secondary`（浅色 `#334155` / 深色高对比），分隔符使用 `text-theme-muted`，状态色沿用已通过 WCAG AA 验证的 `text-theme-success`/`text-theme-danger`。
- 书签行 hover 使用 `hover:bg-theme-hover`（两主题已有 `--hover-bg` 变量），与全站列表 hover 语义一致。
- 测试断言使用 `bg-theme-elevated`、`border-theme-subtle` 且不匹配 `(?:bg|text|border)-white/`，防止后续回退硬编码白色。

## Risks

- 低风险：仅视觉语义类替换，DOM 结构与数值展示不变；相关组件测试与主题 token 测试覆盖。
