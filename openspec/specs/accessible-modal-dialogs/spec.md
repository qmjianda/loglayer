# accessible-modal-dialogs Specification

## Purpose

定义 LogLayer 应用级模态面板的对话框语义、焦点管理与关闭方式，使键盘与读屏用户能够可靠地识别、操作和退出模态面板。

## Requirements

### Requirement: 应用级模态面板具备对话框语义

设置、键盘快捷键、命令面板、诊断浮层四个面板打开时 SHALL 暴露 `role="dialog"` 与 `aria-modal="true"`，并 MUST 具有可访问名称（可由 `Dialog.Title` 提供）。面板标题文本 MUST 保持用户可辨识。

#### Scenario: 设置面板语义

- **WHEN** 设置面板打开
- **THEN** 存在名为“设置”的模态对话框，且 `aria-modal="true"`

#### Scenario: 快捷键面板语义

- **WHEN** 键盘快捷键面板打开
- **THEN** 存在名为“键盘快捷键”的模态对话框，且 `aria-modal="true"`

#### Scenario: 命令面板语义

- **WHEN** 命令面板打开
- **THEN** 存在名为“命令面板”的模态对话框，且 `aria-modal="true"`

#### Scenario: 诊断浮层语义

- **WHEN** 诊断浮层打开
- **THEN** 存在名称包含“Debug Overlay”的模态对话框，且 `aria-modal="true"`

### Requirement: 模态面板焦点进入与归还

面板打开后焦点 SHALL 位于对话框内部；键盘快捷键与命令面板打开后焦点 MUST 直接落在各自搜索输入框；面板关闭后焦点 SHALL 归还到打开前的触发元素（存在时）。

#### Scenario: 快捷键与命令面板初始焦点

- **WHEN** 键盘快捷键面板或命令面板打开
- **THEN** 对应的“搜索快捷键”或“搜索命令”输入框获得焦点

#### Scenario: 关闭后焦点归还

- **WHEN** 用户从触发按钮打开对话框后按 Escape 关闭
- **THEN** 焦点回到该触发按钮

### Requirement: 模态面板统一关闭方式

面板打开时按 `Escape` SHALL 触发关闭；点击关闭按钮 SHALL 触发关闭；设置与快捷键面板的关闭按钮 MUST 保留原有可访问名称。移除手写 `window` 键监听后仍 MUST 保持原有关闭行为。

#### Scenario: Escape 关闭

- **WHEN** 任一迁移后的模态面板打开且焦点位于面板内，用户按下 Escape
- **THEN** 面板的 `onClose` 被调用一次

#### Scenario: 点击关闭按钮

- **WHEN** 用户点击设置面板“关闭设置”或快捷键面板“关闭快捷键面板”按钮
- **THEN** 对应 `onClose` 被调用
