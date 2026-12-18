# remote-picker-keyboard Specification

## Purpose
TBD - created by archiving change fix-remote-picker-escape-close. Update Purpose after archive.

## Requirements

### Requirement: 远程路径选择器 Escape 取消与模态语义

`RemotePathPicker` 打开时，按下 Escape SHALL 关闭选择器（与底部 “Esc 取消” 提示一致）并阻止事件冒泡触发全局快捷键；选择器容器 MUST 暴露模态对话框语义（`role="dialog"`、`aria-modal="true"` 与标题可访问名称）。未打开时 MUST NOT 注册键盘监听。

#### Scenario: 按 Esc 取消

- **WHEN** 路径选择器打开且焦点位于输入框，用户按下 Escape
- **THEN** 调用 `onOpenChange(false)` 关闭选择器
- **AND** 事件不触发 window 上全局 Escape 快捷键

#### Scenario: 模态可访问性

- **WHEN** 路径选择器打开且 title 为“选择路径”
- **THEN** 可通过 `role="dialog"` 与名称“选择路径”定位容器
