# Proposal

## Why

快捷键注册表与组件按钮提示均声明查找框内 `Alt+C`（区分大小写）、`Alt+W`（全字匹配）、`Alt+R`（正则表达式），但仅侧栏 `SearchPanel` 处理了这些键：

- 编辑器内 `EditorFindWidget`（Ctrl+F 查找条）完全没有 Alt+C/W/R 处理，按钮提示与实际行为不符，违反 shortcut-discovery“展示键位必须与实际一致”；
- `SearchPanel` 处理 Alt 键时未 `preventDefault`，macOS Option/浏览器快捷键可能继续产生字符输入或触发默认行为。

## What Changes

- `EditorFindWidget` 输入框 keydown 增加 Alt+C/W/R 切换 `caseSensitive`/`wholeWord`/`regex`，优先用 `event.code` 兼容 macOS Option 产生的特殊字符。
- `SearchPanel` Alt 分支补充 `e.preventDefault()`。
- 两个组件各新增 Alt 快捷键回归测试，同步 OpenSpec `find-widget-shortcuts`。

## Capabilities

### Modified Capabilities

- `find-widget-shortcuts`（新增）：查找框 Alt+C/W/R 选项切换与默认行为阻止契约。

## Impact

- 前端：`frontend/src/components/EditorFindWidget.tsx`、`SearchPanel.tsx` 及对应测试。
