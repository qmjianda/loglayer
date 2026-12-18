# Design

## Context

RemotePathPicker 的头像按钮和错误提示是早期实现遗留的字符图标；项目其他组件已统一使用 lucide-react 矢量图标，且 UI 规范要求禁止 emoji 图标、可点击按钮使用 cursor-pointer（`rpp-close-btn` CSS 已含 cursor:pointer）。

## Decisions

- 错误提示保留外层 `.rpp-error` 布局，内部改为 flex 容器包裹 `<AlertCircle size={14} aria-hidden="true" />` + 原 `error` 文本；图标 aria-hidden 避免读屏器额外朗读，错误文本成为 span 的纯文本内容，`findByText('目录加载失败')` 可精确匹配。
- 关闭按钮用 `<X size={16} aria-hidden="true" />` 替换 `✕`，保留 `aria-label="关闭"`，并显式 `type="button"` 避免未来置于表单中误提交。
- 不改变目录加载、错误捕获、Esc 关闭与焦点返回行为。

## Risks

- 低风险：纯图标替换与可访问语义；既有 5 个 RemotePathPicker 测试与新增测试覆盖。
