# Spec Delta

## ADDED Requirements

### Requirement: 输入态全局快捷键让位

当焦点位于 `<input>`、`<textarea>` 或 `contentEditable` 控件内时，图层撤销/重做（Ctrl/Cmd+Z / Shift+Z / Y）、跳转到行（Ctrl/Cmd+G）与书签导航（F2 / Shift+F2）等全局快捷键 MUST NOT 拦截浏览器/输入框原生行为或触发全局动作；Ctrl/Cmd+F 保持例外（任意焦点均聚焦查找框）。

#### Scenario: 输入框内文本撤销不被拦截

- **WHEN** 焦点位于搜索框或图层配置输入框内，用户按 Ctrl/Cmd+Z、Ctrl/Cmd+Shift+Z 或 Ctrl/Cmd+Y
- **THEN** 不触发图层 undo/redo
- **AND** 不调用 preventDefault，输入框原生文本撤销/重做正常

#### Scenario: 输入框内 Ctrl+G / F2 不触发全局动作

- **WHEN** 焦点位于输入框内按 Ctrl/Cmd+G 或 F2
- **THEN** 不打开跳转行浮层、不跳转书签

#### Scenario: 非输入态快捷键不受影响

- **WHEN** 焦点不在输入控件内按 Ctrl/Cmd+Z 或 Ctrl/Cmd+G
- **THEN** 图层撤销/打开跳转行浮层按原有行为执行
