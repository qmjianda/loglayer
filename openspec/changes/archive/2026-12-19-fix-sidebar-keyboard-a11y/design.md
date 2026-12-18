# Design

## Context

`FileTree` 已具备 treeitem 语义与方向键/Enter/Space 操作，但外层的 `UnifiedPanel` 分区标题与最近/历史列表仍是鼠标专用 `div`，键盘用户无法访问主要导航入口；e2e 依赖 `div[title="点击重新打开"]` 与 `data-testid="recent-file"`，因此保留原外层元素与属性，仅补充角色/焦点/键盘处理。

## Decisions

- 通用键盘激活 helper 仅响应 `e.target === e.currentTarget` 且 key 为 Enter/Space，`preventDefault` 后执行动作；嵌套按钮事件不会触发父行打开。
- 最近文件分区标题拆为“标题切换区 + 清空按钮”两个同级交互元素，避免 role=button 内嵌 button 的语义冲突；保留原布局样式。
- 最近/历史行保留原生 `div` 外层以兼容现有 e2e 选择器（`data-testid="recent-file"`、`div[title="点击重新打开"]`），增加 `role="button"`、`tabIndex` 与键盘处理。
- 折叠标题暴露 `aria-expanded={!collapsed}`；SVG 图标加 `aria-hidden` 防止噪声。
- 纯中文按钮文案“浏览并打开”不影响现有 e2e 的 `:has-text("浏览并打开")` 选择器。

## Risks

- 低：仅新增语义与键盘事件，鼠标点击/布局保持；组件测试 + 相关 e2e 覆盖。
