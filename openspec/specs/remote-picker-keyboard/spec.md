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

### Requirement: 路径选择器关闭后焦点返回触发元素

`RemotePathPicker` 打开时 SHALL 记录当时的焦点元素；取消/关闭（Escape/取消/关闭按钮/遮罩点击）或卸载后 MUST 将焦点还回该触发元素，避免键盘焦点丢失到页面 body；成功选择文件或文件夹后 MUST NOT 强制把焦点拉回触发元素。

#### Scenario: 关闭后恢复焦点

- **WHEN** 用户从“浏览并打开”按钮打开选择器后按 Escape 或点击取消关闭
- **THEN** 焦点回到“浏览并打开”按钮

#### Scenario: 成功选择路径

- **WHEN** 用户在选择器中点击文件或“选择此文件夹”成功打开内容
- **THEN** 不强制将焦点拉回触发按钮，让焦点留给新打开的内容

#### Scenario: 卸载时恢复焦点

- **WHEN** 选择器处于打开状态时组件卸载
- **THEN** 焦点返回打开前记录的触发元素

### Requirement: 路径选择器关闭或卸载后在途目录响应失效

`RemotePathPicker` 在目录请求在途时关闭、卸载或依赖变化后，MUST 使旧请求失效；迟到的成功或失败响应 MUST NOT 更新目录/错误/加载状态，且 MUST NOT 写入或覆盖 `localStorage` 上次路径记忆（`remotePickerLastPath`）。关闭后重新打开 MUST 正常加载初始目录并按最新成功响应更新记忆。

#### Scenario: 关闭后迟到成功响应不覆盖上次路径

- **WHEN** 用户打开选择器（请求尚未返回）后关闭，随后旧目录请求成功返回
- **THEN** 上次路径记忆保持关闭前的已保存值
- **AND** 不写回被取消目录的路径

#### Scenario: 卸载后迟到响应不写存储

- **WHEN** 选择器打开且目录请求未返回时组件卸载，随后旧请求成功返回
- **THEN** 不更新上次路径记忆且不抛出状态更新错误

#### Scenario: 正常重新打开仍更新记忆

- **WHEN** 选择器重新打开且新请求成功返回目录
- **THEN** 目录内容正常展示且上次路径记忆更新为最新成功目录
