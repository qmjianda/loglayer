# Design

## 决策

- 搜索结果：`SearchPanel` 以 `matchCount > 0` 隐藏技巧区；结果按钮 `title` 直接使用完整 `row.line`，隐藏行追加说明。
- 监视浮层：`LogViewer` 新增 `isActive`（默认 true），`EditorArea` 传入 panel 级 `isPanelActive`；仅 `watching && isActive` 渲染浮层。监视状态和内容更新不受影响。
- 大列表：在文件树行、工作区结果行增加 Tailwind 任意属性 `[content-visibility:auto]` 与 `[contain-intrinsic-size:...]`，不改变 DOM 结构与交互，仅让浏览器跳过离屏布局。
- 命令面板：`useCommands` 的 keydown 在判断输入框之前先处理 `Mod+Shift+P` 与 `F1`，其余快捷键仍遵守输入框保护。
- 不引入新依赖。

## 测试

- SearchPanel：matchCount>0 时无“搜索技巧”，清空后恢复。
- SearchResultsPanel：结果按钮 title 含完整内容；隐藏行 title 含隐藏说明。
- LogViewer：isActive=false 时不渲染监视浮层；true 时渲染。
- useCommands：输入框聚焦按 Ctrl+Shift+P 打开命令面板，按 `?` 不打开快捷键面板。
- FileTree/WorkspaceSearchPanel：现有交互测试保持通过（离屏提示不改变 DOM 语义）。
