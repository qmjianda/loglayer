# 自研组件产品化设计

## Context

上一轮 `ui-productization` 处理了应用外壳；本轮针对仍使用早期实现的自研组件。它们集中在 `frontend/src/components` 内，复用现有依赖（react-virtuoso、lucide-react、Radix ContextMenu、sonner），不引入新的状态或 UI 框架。

## Goals / Non-Goals

**Goals：**

- 统一主题变量，修复浅色主题下的硬编码深色区域。
- 补齐键盘焦点、ARIA 语义、边界避让和错误反馈。
- 修正搜索结果无界加载问题，并虚拟化大结果集。
- 为文件树增加右键菜单与键盘导航。

**Non-Goals：**

- 不重写图层管线、文件索引或搜索算法。
- 不改变 RemotePathPicker、命令面板和设置面板的既有交互。
- 不为文件树实现拖拽移动或文件管理（重命名/删除磁盘文件）能力。

## Decisions

### 1. 主题修复直接使用现有 token

`bg-dark-*`、`text-gray-*`、`border-[#...]` 替换为 `bg-theme-*`、`text-theme-*`、`border-theme-*`；语义色（红/绿/蓝/黄）保留，但浅色主题下改用可读的明度。JSON 语法色使用现有 `--color-success` / `--color-info` / `--color-warning` 变量，避免新增主题 token。

### 2. 文件树使用 Radix ContextMenu

`@radix-ui/react-context-menu` 已安装。每个文件/文件夹行包一层 `Root/Trigger`，菜单内容使用主题 token。菜单动作通过新增 props 注入：
- `onFileRemove(fileId)`：关闭已打开文件（复用现有 `handleFileRemove`）。
- `onFileRemoveFromHistory(fileId)`：从历史移除（复用现有 `handleFileRemoveFromHistory`）。
- `onRefresh(path)`：重新加载当前目录（组件内部）。

行级键盘与 tree 语义直接加在行元素上，不引入新的树组件。

### 3. 搜索结果改为 Virtuoso + 显式分页

旧实现有两个问题：注释称虚拟化但实际 `results.map` 全量渲染；`loadMore` 被状态依赖的 effect 反复触发，打开搜索即连续拉取全部分页。新实现：
- `react-virtuoso` 渲染 `results`，`endReached` 触发下一页。
- `loadedCountRef` + `loadingRef` 防止重复请求与 0 依赖循环。
- 文件/查询变化时重置并只拉第一页。
- 结果行高亮复用 `renderWithIsolation('HIGHLIGHT', ...)`，与日志视图使用同一规则引擎。
- 错误状态保留已加载结果并显示重试。

### 4. 浮层边界与键盘

- `BookmarkPopover` 用 `useLayoutEffect` 测量并 clamp 到 `window.innerWidth/Height - 8px`。
- `EditorGoToLineWidget` 接收可选 `currentLine`，初始化值与选中状态；`AppOverlays` 从 `highlightedIndex + 1` 传入。
- `JsonTreeView` 节点使用 `role="treeitem"`、`tabIndex=0`、Enter/Space 切换；叶子值提供复制按钮。
- 取色器预览改为 `<button>`，色板按钮添加 `aria-pressed`，HEX 输入增加错误提示。

## Risks / Trade-offs

- Virtuoso 在 jsdom 中没有真实高度；Vitest 会 mock 它并只验证分页/渲染数据逻辑，滚动行为由 Playwright 或手动验证。
- 文件树每个节点都创建 ContextMenu Root，节点多时有一定开销；Content 只在右键时挂载，可接受。
- 跳转行预填当前行可能改变既有用户肌肉记忆；默认全选使得直接输入即可覆盖，符合 VS Code 习惯。
