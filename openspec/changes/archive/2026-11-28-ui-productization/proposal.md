## Why

LogLayer 已具备分屏、搜索、图层、书签等核心能力，但交互入口分散、部分设置项没有实际效果，状态栏与快捷键说明也与真实行为存在偏差。用户需要像常见桌面工具一样，在不查文档的情况下发现并完成分屏、关闭面板、复制路径、调整视图和查找快捷键等操作。

## What Changes

- 为 dockview 标签页增加中文右键菜单：向右/向下分屏、复制文件路径、关闭、关闭其他、关闭全部；分屏使用当前面板的文件在新组中打开，布局继续随工作区持久化。
- 新增分屏快捷键（`Ctrl/Cmd + \`、`Ctrl/Cmd + Shift + \`）与命令面板命令，并补充“关闭当前面板”等面板操作。
- 建立统一的快捷键定义与平台化显示（macOS 使用 Command），快捷键面板支持搜索；按 `?` 打开快捷键面板，`F1` 打开命令面板。
- 命令面板中文化并补齐面板、视图、复制、缩放、主题、设置、帮助等命令，显示真实快捷键提示。
- 顶部标题栏增加“搜索命令”入口和分屏按钮；状态栏改为真实信息与可点击操作（跳转到行、选中统计），移除无效的 `Tab Size` / 固定列号展示，并用 SVG 图标替代 emoji。
- 清理设置面板中没有接线的选项（窗口位置、文件编码、后端地址、同步图层等），只保留真实生效的设置；设置面板、快捷键面板、命令面板与帮助页统一使用主题变量，修复浅色主题对比度。
- 复制操作统一走剪贴板工具并提供成功/失败提示；挂载全局 Toast。
- 重新显示侧栏“搜索”入口，并改善未打开文件时的右侧检视空状态。

## Capabilities

### New Capabilities

- `shortcut-discovery`: 集中定义、展示与触发应用快捷键，提供可搜索的快捷键面板和可发现更多命令的命令面板。
- `app-shell-controls`: 顶部命令入口、状态栏真实状态与控制、设置项有效性和明暗主题一致性。

### Modified Capabilities

- `dockview-split`: 增加标签页操作菜单、显式分屏/关闭命令及复制文件路径的行为要求。

## Impact

- 前端：`App.tsx`、`EditorArea.tsx`、`StatusBar.tsx`、`CommandPalette.tsx`、`KeyboardShortcutsPanel.tsx`、`SettingsPanel.tsx`、`HelpPanel.tsx`、`LogViewer.tsx`、`InspectorPanel.tsx`、`Sidebar.tsx`。
- 新增前端工具：快捷键注册表、剪贴板封装、dockview 面板操作函数；新增测试。
- 不引入新的运行时依赖；继续使用 dockview、lucide-react、sonner 与现有主题变量。
- 不改变后端 API、文件索引、搜索和图层管线。
