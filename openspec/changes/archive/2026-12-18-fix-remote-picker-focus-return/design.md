# Design

## Context

Radix 模态对话框（设置/命令面板/快捷键）已有 focus-return；`RemotePathPicker` 自研弹层缺少该行为。其内部 cmdk 输入框 `autoFocus` 在 React 提交阶段聚焦，若在 passive `useEffect` 里读取 `document.activeElement` 会读到输入框而非触发按钮（先实现即复现测试失败）。

## Decisions

- 用 `wasOpenRef` 跟踪 `open` 上升沿，在渲染阶段读取当前 `document.activeElement` 存入 `previouslyFocusedRef`（SSR 安全 guard）；渲染阶段不产生外部副作用，仅记录 DOM 引用。
- 用 `selectedRef` 标记成功选择路径；`useEffect([open])` 在 `open=false` 或卸载 cleanup 时仅未选择路径时恢复焦点。成功选择后不把焦点从新打开内容拉回侧栏按钮（保留 e2e 键盘上下文菜单目标行为）。
- 不实现完整 focus trap（范围外），仅补齐关闭焦点返回与已有 dialog/aria/Escape 语义。

## Risks

- 低风险：焦点恢复仅在关闭/卸载时调用；若触发元素已从 DOM 移除，`focus()` 无效果不抛错。
