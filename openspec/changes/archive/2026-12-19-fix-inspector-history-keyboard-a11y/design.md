# Design

## Context

左侧 `UnifiedPanel` 已在上轮具备键盘激活，但右侧检视台折叠区与书签列表、搜索历史列表仍为鼠标专用 `div`。同时 `InspectorPanel` 内联定义 `SectionHeader` 组件，状态更新时函数身份变化会让 React 卸载重挂载标题 DOM，导致键盘焦点丢失。

## Decisions

- 将键盘激活规则抽为 `handleActivationKey(event, action)`：仅响应 Enter/Space，`target !== currentTarget` 时忽略嵌套按钮冒泡，`preventDefault` 后执行动作；`UnifiedPanel` 复用同一实现。
- 将 `SectionHeader` 提升到模块级并接收 `expanded` 布尔，稳定组件身份，折叠切换后标题 DOM 复用、焦点保留。
- 书签区标题拆为“标题切换区 + 清除全部按钮”同级结构，避免 `role="button"` 内嵌 `<button>` 语义冲突；保留原有文本与 `清除全部` 行为。
- 书签条目与历史条目保留外层 `div`（兼容既有样式与事件处理），增加 `role="button"`、`tabIndex` 与键盘激活；嵌套删除按钮声明 `type="button"`，键盘/点击删除不触发父条目动作。
- 不改变鼠标点击、布局 class 与数据流。

## Risks

- 低：仅键盘/ARIA 语义与组件稳定化；目标组件测试、相关 e2e 与全量门禁覆盖。
