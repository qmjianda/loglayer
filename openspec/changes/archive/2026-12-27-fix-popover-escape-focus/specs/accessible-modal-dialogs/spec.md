## ADDED Requirements

### Requirement: 非 Radix 浮层统一 Escape 关闭与焦点归还

书签注释浮层与保存预设浮层 MUST 在浮层根容器统一处理 `Escape`：无论焦点位于输入框还是确认/取消/移除/保存按钮，按 `Escape` MUST 关闭浮层、阻止默认行为并阻止事件冒泡到全局 Escape 处理器（不得顺带清空搜索、收起查找条或取消图层选中）。浮层打开前若存在可聚焦触发元素，关闭卸载后 MUST 将焦点归还该元素（触发元素已从文档移除时忽略）。书签注释浮层 MUST 暴露 `role="dialog"`、`aria-modal="true"` 与可访问名称；保存预设浮层 MUST 暴露 `role="dialog"` 与可访问名称“保存预设”，其按钮 MUST 声明 `type="button"`。

#### Scenario: 书签注释按钮聚焦时按 Escape

- **WHEN** 书签注释浮层打开且焦点位于“保存修改”“移除书签”或“取消”按钮上，用户按 `Escape`
- **THEN** 浮层关闭（`onClose` 调用一次）
- **AND** 全局 `window` Escape 监听不收到该事件
- **AND** 对话框具有 `aria-modal="true"`

#### Scenario: 保存预设按钮聚焦时按 Escape

- **WHEN** 保存预设浮层打开且焦点位于“确认”或“取消”按钮上，用户按 `Escape`
- **THEN** 浮层关闭且不调用保存回调
- **AND** 全局 `window` Escape 监听不收到该事件
- **AND** 弹层可通过角色与名称“保存预设”定位，按钮 `type="button"`

#### Scenario: 关闭后焦点归还触发元素

- **WHEN** 用户从可聚焦触发按钮打开书签注释浮层或保存预设浮层，随后关闭浮层
- **THEN** 文档焦点回到打开前的触发按钮
