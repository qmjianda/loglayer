# Spec Delta

## ADDED Requirements

### Requirement: 路径选择器关闭后焦点返回触发元素

`RemotePathPicker` 打开时 SHALL 记录当时的焦点元素；关闭（Escape/取消/选择/遮罩）或卸载后 MUST 将焦点还回该触发元素，避免键盘焦点丢失到页面 body。

#### Scenario: 关闭后恢复焦点

- **WHEN** 用户从“浏览并打开”按钮打开选择器后按 Escape 或点击取消关闭
- **THEN** 焦点回到“浏览并打开”按钮

#### Scenario: 卸载时恢复焦点

- **WHEN** 选择器处于打开状态时组件卸载
- **THEN** 焦点返回打开前记录的触发元素
