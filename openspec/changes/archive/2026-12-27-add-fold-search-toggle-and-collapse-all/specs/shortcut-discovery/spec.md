# shortcut-discovery Delta

## ADDED Requirements

### Requirement: 全部折叠快捷键可发现且输入态让位

“全部折叠隐藏段”SHALL 注册到统一快捷键注册表并出现在快捷键面板与命令面板中，非 macOS 显示 `Ctrl + Alt + [`、macOS 显示 `⌘ + Option + [` 等平台化键位；实际监听 MUST 使用物理键 `BracketLeft` 识别以避免 Option/Alt 组合产生不同字符。焦点位于 input、textarea、select 或 contentEditable 控件时 MUST 不触发该快捷键，也不 `preventDefault`。

#### Scenario: 快捷键面板展示
- **WHEN** 用户打开快捷键面板并搜索“折叠”
- **THEN** 显示“全部折叠隐藏段”及平台化键位
- **AND** 触发后折叠当前文件的全部展开隐藏段

#### Scenario: 输入框内不触发
- **WHEN** 焦点在搜索输入框内按下 `Ctrl/Cmd+Alt+[`
- **THEN** 不调用全部折叠命令
- **AND** 事件不被快捷键处理器阻止
