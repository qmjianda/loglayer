# Design

## Context

仓库已有 `cursor-pointer` 使用约定，但 30+ 个按钮通过散落 className 未覆盖（如 Sidebar 搜索/工作区按钮 computed cursor=default，而显式带类的设置按钮=pointer）。逐组件补类容易遗漏且后续新增控件仍会回退。

## Decisions

- 在全局基础样式层（`index.css`）声明元素级规则：
  `button:not(:disabled), [role="button"]:not([aria-disabled="true"]) { cursor: pointer; }`；
  `button:disabled, [role="button"][aria-disabled="true"] { cursor: not-allowed; }`。
- 保留组件现有 Tailwind `cursor-pointer` 类，无破坏性；CSS 元素选择器优先级高于单类工具类，但值语义一致。
- 增加 CSS 契约测试（读取 index.css）与 Playwright 真实计算样式断言，防回归。

## Risks

- 低风险：仅光标样式；若个别按钮需要特殊光标（当前无）需以更具体类覆盖。
