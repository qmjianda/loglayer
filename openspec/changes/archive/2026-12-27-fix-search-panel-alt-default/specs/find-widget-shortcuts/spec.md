# Spec Delta

## ADDED Requirements

### Requirement: 侧栏搜索框仅拦截已定义的 Alt 快捷键

`SearchPanel` 搜索输入聚焦且按下 `Alt` 组合键时，仅当组合匹配 `Alt+C`、`Alt+W` 或 `Alt+R`（含 macOS Option 改变 `event.key` 时以物理 `code` 识别）MUST 调用 `preventDefault` 并切换对应配置；其他未定义的 `Alt+X` 等组合 MUST NOT 切换任何搜索选项，也 MUST NOT 调用 `preventDefault`（保持输入法/浏览器默认行为）。

#### Scenario: 未定义 Alt 组合不拦截

- **WHEN** 焦点在侧栏 `SearchPanel` 搜索输入框并按 `key="x"`、`code="KeyX"`、`altKey=true`
- **THEN** 不调用 `setConfig` 切换任何选项
- **AND** 键盘事件 `defaultPrevented` 为 false（`fireEvent.keyDown` 返回 true）
