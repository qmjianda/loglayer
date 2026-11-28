# UI 产品化与交互完善设计

## Context

动机见 [proposal](proposal.md)，行为与验收条件见各 delta spec。现有实现已经使用 dockview 7、lucide-react、sonner 和 CSS 主题变量，但交互入口分散在 `useCommands`、`useUIState`、`LogViewer` 与各组件内，部分设置项与状态栏文案从未接线。本次变更优先复用现有依赖和 dockview 能力，不新建面板系统或快捷键框架。

## Goals / Non-Goals

**Goals:**

- 分屏、关闭、复制路径等常用操作可从标签页右键菜单和命令面板发现，并具备快捷键。
- 快捷键说明、命令面板提示与实际生效的键位一致，且按平台显示。
- 状态栏只展示真实状态；设置面板只保留实际生效的选项。
- 浅色与深色主题下，命令面板、快捷键面板、设置与帮助页保持可读对比度。

**Non-Goals:**

- 不引入新的编辑器内核、拖拽库或状态管理库。
- 不实现文件编码切换、窗口位置记忆、后端地址热切换等当前架构不支持的设置。
- 不改变日志索引、搜索、图层或文件监视行为。

## Decisions

### 1. 使用 dockview 原生标签页菜单与面板 API

`DockviewReact` 的 `getTabContextMenuItems` 已支持内置关闭项和自定义菜单项。菜单项直接调用 `panel.api.close()`、`group.panels` 与 `api.addPanel`，不另建浮层。分屏通过 `addPanel` 复制当前面板的 `component`、`title` 与 `params`，并用 `position: { referencePanel, direction: 'right' | 'below' }` 放入新组；id 使用当前面板 id 加会话内稳定后缀。这样布局仍由现有 `toJSON/fromJSON` 持久化，关闭面板仍触发原有文件会话释放逻辑。

提取纯函数 `splitPanel(api, panel, direction)` 与 `closeActivePanel(api)` 便于单元测试，EditorArea 菜单、顶部按钮和命令面板共用同一实现。

**备选：** 自建标签页组件可以完全控制外观，但会重复 dockview 的溢出、拖拽和可访问性逻辑；本次直接使用原生菜单。

### 2. 快捷键注册表是展示与命令提示的单一来源

新增 `frontend/src/constants/shortcuts.ts`，以 `Mod+Shift+P` 这类平台无关写法定义分类、描述和键位。`formatShortcut` 在 macOS 显示 `⌘`，其他平台显示 `Ctrl`。快捷键面板、命令面板和帮助页从注册表读取展示文案。事件监听仍留在现有 hooks，避免一次性重写所有键位处理；新增键位统一使用 `matchesShortcut` 判断。

新增键位：`F1`（命令面板）、`?`（快捷键）、`Mod+\`（向右分屏）、`Mod+Shift+\`（向下分屏）、`Mod+J`（检视面板）、`Mod+=` / `Mod+-` / `Mod+0`（字体缩放）。`Alt+W` 关闭当前面板，避免与浏览器保留的 `Ctrl+W` 冲突。

### 3. 命令面板与快捷键面板共用命令元数据

`useCommands` 继续作为命令数组来源，补充面板、视图、复制、缩放、主题和帮助命令；command 的 `shortcut` 使用格式化后的平台文案。面板中文化，空结果、键盘导航与禁用项行为对齐常见命令面板。快捷键面板增加搜索框，按分类过滤，并显示当前平台键位。

### 4. 状态栏与设置只展示真实状态

状态栏移除始终为 `UTF-8` 的伪下拉、固定 `Tab Size: 2` 与 `Col 1`。保留编码只读标识（带 title 说明当前仅支持 UTF-8），行号改为可点击的“行 N”并触发跳转到行；新增选中行/字符统计；图标使用 lucide-react。设置面板删除未接线的字段：
`autoOpenLastFile`、`rememberWindowPosition`、`fileEncoding`、`searchHighlightAll`、`virtualScrollBuffer`、`layerPresetDefault`、`syncLayersOnOpen`、`backendUrl`。保留主题、字体、行号、标尺、换行、空白、搜索默认项、搜索历史上限、缓存与调试模式。

### 5. 剪贴板与反馈

新增 `copyText`：优先 `navigator.clipboard.writeText`，不可用时回退到临时 textarea + `execCommand('copy')`，返回布尔值。所有复制入口（选中内容、整行、文件路径）调用统一封装，并通过 sonner 显示简短成功/失败提示。`ToastContainer` 挂载到 App 根部，颜色使用主题变量。

### 6. 顶部命令入口和主题一致性

标题栏中间增加命令搜索按钮（点击打开命令面板，显示 `Ctrl/Cmd + Shift + P`），右侧增加分屏按钮。Settings、KeyboardShortcutsPanel、CommandPalette、HelpPanel 使用现有主题 token，替换硬编码 `bg-dark-*`、`text-white` 和 emoji；侧栏恢复搜索视图入口。

## Risks / Trade-offs

- 分屏复制同一文件会产生多个面板引用同一 `fileId`；现有“关闭最后一个引用才释放会话”的逻辑已覆盖，需通过单元/端到端测试确认关闭一个分屏不会释放另一个。
- `Ctrl+\` 在部分键盘布局下依赖 `event.code === 'Backslash'`，实现时同时接受 `key` 与 `code`。
- 浏览器保留键（如 `Ctrl+W`）无法可靠拦截，因此文档和面板使用 `Alt+W` 关闭当前面板。
- 删除设置字段后，旧 localStorage 中的多余字段会被忽略；`useSettings` 的默认值合并逻辑保持向后兼容。

## Migration

无需数据迁移。旧设置中的已删除字段在读取时被忽略，保存后自然消失。工作区布局无需变更，dockview 序列化格式不变。
