# Spec Delta

## ADDED Requirements

### Requirement: 局部 Escape 消费隔离与全局 defaultPrevented 守卫

书签注释浮层、跳转行输入框、侧栏搜索框等局部组件处理 Escape SHALL 阻止事件冒泡，避免同时触发全局 Escape（收起查找条/清空搜索）；全局键盘监听 MUST 在事件已 `defaultPrevented` 时跳过后续快捷键处理。

#### Scenario: 书签注释浮层 Escape

- **WHEN** 焦点在书签注释输入框并按 Escape
- **THEN** 浮层关闭且事件不冒泡到 window 全局处理器

#### Scenario: 跳转行浮层 Escape

- **WHEN** 跳转行输入框聚焦并按 Escape
- **THEN** 浮层关闭且不触发全局 Escape 行为

#### Scenario: 侧栏搜索框 Escape

- **WHEN** 侧栏搜索框输入内容后按 Escape
- **THEN** 本地搜索被清空且全局处理器不重复执行

#### Scenario: 已 preventDefault 事件

- **WHEN** 任意处理器已对 Escape 调用 `preventDefault`
- **THEN** 全局快捷键监听不执行收起/清空逻辑
