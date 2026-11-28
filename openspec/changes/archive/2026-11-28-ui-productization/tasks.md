# Tasks

按 ATDD 执行：先为各 Scenario 编写可追溯的 Vitest/Playwright 验收测试并确认失败，再实现到绿。前端逻辑优先用 Vitest，跨面板/浮层交互用 Playwright。

## 1. 快捷键与命令发现

- [x] 1.1 建立 `shortcuts` 注册表与 `formatShortcut`/`matchesShortcut`；Vitest 覆盖 macOS/非 macOS 平台化文案、键位匹配与注册表无重复 id。
- [x] 1.2 重写快捷键面板：从注册表渲染、支持按描述/分类/键位搜索、无结果提示、主题 token；Vitest 覆盖过滤和无结果场景。
- [x] 1.3 命令面板中文化并补齐命令：分屏、关闭面板、复制路径、视图、缩放、主题、设置、帮助；Vitest 覆盖无结果、禁用项与命令执行。
- [x] 1.4 接入 `F1`、`?`、`Ctrl/Cmd + \`、`Ctrl/Cmd + Shift + \`、`Alt + W`、`Ctrl/Cmd + J` 与字体缩放快捷键；Vitest 覆盖输入框聚焦时不误触。

## 2. 分屏与复制

- [x] 2.1 实现 `splitPanel`/`closeActivePanel` 纯函数；Vitest 验证新面板携带相同参数、使用 right/below 位置、id 唯一，关闭调用面板 API。
- [x] 2.2 在 EditorArea 启用 dockview `getTabContextMenuItems`，提供中文分屏/复制路径/关闭/关闭其他/关闭全部菜单；Vitest 覆盖菜单项构造，Playwright 验证右键与顶栏分屏均出现两个面板；布局持久化沿用现有 dockview 序列化机制。
- [x] 2.3 实现 `copyText` 剪贴板封装与成功/失败提示；Vitest 覆盖 clipboard API、回退路径与失败结果；Playwright 验证右键复制文件路径后剪贴板内容。
- [x] 2.4 在 LogViewer 选中内容/整行复制和文件路径复制中接入统一封装与 Toast；挂载 `ToastContainer`。

## 3. 应用外壳与设置

- [x] 3.1 顶部栏增加命令搜索入口和分屏按钮，显示平台化快捷键；Playwright 覆盖命令入口与分屏按钮。
- [x] 3.2 状态栏改为真实状态：可点击行信息打开跳转、选中行/字符统计、只读编码说明、移除伪 Tab Size/Col 1、lucide 图标；Vitest 覆盖点击与选中统计渲染。
- [x] 3.3 清理设置字段与表单，仅保留真实生效项，替换 emoji 图标，保存/重置/清缓存显示 Toast；Vitest 验证不支持字段不再渲染。
- [x] 3.4 修复 CommandPalette、KeyboardShortcutsPanel、SettingsPanel、HelpPanel 的浅色主题 token；Playwright 在浅色主题下截图/断言关键浮层对比度。恢复侧栏搜索入口并改善检视面板空状态。

## 4. 集成验收

- [x] 4.1 运行 `npx tsc --noEmit`、`npm run lint`、`npm run test`、`npm run build` 并通过。
- [x] 4.2 运行新增 Playwright 用例与分屏、搜索、滚动回归，按 spec Scenario 逐条核对证据。
- [x] 4.3 更新应用内帮助与 README 快捷键/设置说明，确保文档与实现一致。
