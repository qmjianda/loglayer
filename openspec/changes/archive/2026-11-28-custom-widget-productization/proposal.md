## Why

上一轮产品化集中在外壳（顶部栏、状态栏、设置、命令与分屏），但项目里仍有一批自研组件在交互与显示上停留在早期实现：图层面板、动态表单、取色器、书签浮层、跳转行、JSON 树、搜索结果和文件树。它们在浅色主题下大量使用硬编码深色，部分浮层会越出视口，搜索结果会无界加载，文件树缺少右键菜单和键盘操作。需要按同样的产品化标准补齐。

## What Changes

- 图层面板、动态表单、取色器统一使用主题变量，补齐键盘焦点、ARIA 状态、颜色输入校验和可见反馈。
- 书签注释浮层：主题化、视口内自动避让、对话框语义、快捷键与按钮可访问名称。
- 跳转到行：主题化、默认带入当前行并全选、输入校验与错误提示、ARIA。
- JSON 树：主题化、键盘展开/折叠、复制值、空/非法 JSON 状态。
- 搜索结果：调整搜索面板与结果列表的纵向布局，使用 react-virtuoso 虚拟化，修正初始加载会连续拉取全部分页的问题，支持搜索词高亮、错误态和当前项定位。
- 文件树：主题化、中文加载/空态、右键菜单（打开、复制路径、刷新、关闭文件、从历史移除）、行级键盘操作与 tree 语义。

## Capabilities

### New Capabilities

- `layer-widgets`: 图层列表、图层配置表单与取色器的交互、可访问性与明暗主题一致性。
- `log-overlays`: 书签注释、跳转到行、JSON 树和搜索结果的浮层/列表交互与显示。
- `file-tree-navigation`: 文件树的右键菜单、键盘导航、状态文案与主题表现。

### Modified Capabilities

<!-- 不修改既有能力的 spec 级行为；本次为自研组件的新增/细化体验。 -->

## Impact

- 前端：`LayersPanel.tsx`、`DynamicUI/*`、`BookmarkPopover.tsx`、`EditorGoToLineWidget.tsx`、`JsonTreeView.tsx`、`SearchPanel.tsx`、`SearchResultsPanel.tsx`、`FileTree.tsx`、`UnifiedPanel.tsx`、`AppOverlays.tsx`、`SidebarView.tsx`、`App.tsx`。
- 复用现有依赖：`react-virtuoso`、`lucide-react`、`@radix-ui/react-context-menu`、`sonner`。
- 测试：新增 Vitest 组件测试与 Playwright 浅色主题/文件树验收；不新增后端 API。
