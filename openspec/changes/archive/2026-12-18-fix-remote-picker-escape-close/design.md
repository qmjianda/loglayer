# Design

## Context

组件用 cmdk `Command` 组合而非 Radix Dialog，Escape 无内建关闭行为；window 上已有全局 Escape 处理（useUIState）。底部提示 `Esc 取消` 是既有的 UX 承诺。

## Decisions

- 在既有 keydown effect 中识别 `Escape && !e.defaultPrevented`，注册为 capture 监听：先于全局 bubble 监听执行，调用 `preventDefault` + `stopPropagation` 阻断全局收起/清空，再 `onOpenChange(false)`。
- 容器加 `role="dialog"` / `aria-modal="true"` / `aria-label={title}`，让测试与辅助技术获得模态语义。
- 保留现有点击遮罩/关闭按钮/取消按钮行为；Ctrl+R 逻辑不变。

## Risks

- 低风险：仅在选择器打开时拦截 Escape；关闭后不注册监听。
