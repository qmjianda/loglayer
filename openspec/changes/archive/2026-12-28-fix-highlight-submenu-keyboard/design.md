# Design

- **根因归类**：「自研弹出菜单的子菜单层次化键盘语义缺失：触发项无 ArrowRight/Enter 展开并移焦首项，子菜单项无 ArrowLeft/Escape 收起并归还父项；父级 document 捕获阶段 Escape 监听未给子菜单留逐层收口，直接关闭整棵菜单」。
- **实现要点**：
  - `HighlightColorMenu` 在触发项 `onKeyDown` 处理 `ArrowRight`/`ArrowLeft`/`Enter`/`Space`：展开时记录 `focusFirstOnOpenRef`，待子菜单渲染后由 effect 通过共享 `getMenuItems(submenu)` 聚焦首个子项并同步父菜单 OnFocus roving tabindex。
  - 子菜单 `onKeyDown` 处理 `ArrowLeft`/`Escape` 收起子菜单并归还焦点到触发项；鼠标 `onClick`（非键盘激活）保持切换语义不变。
  - 子菜单展开时挂载 `window` 捕获阶段 `keydown` 监听：仅当焦点位于高亮菜单（触发项/子菜项）时 `preventDefault + stopPropagation` 消费 `Escape`，在父级 `document` 捕获监听之前调用 `closeSubmenu(true)`；焦点在父菜单其他项时仍由父级关闭整棵菜单。
- **全仓同类扫描**：`rg "aria-haspopup|role=\"menu\"|role='menu'" frontend/src` 仅 `HighlightColorMenu` 具备嵌套子菜单；`AddLayerMenu`、`LogViewerOverlays` 为单层菜单；`BookmarkPopover`/`SavePresetPopover` 为 dialog 语义；`Fixture`/树组件 ArrowLeft/ArrowRight 为树展开语义非菜单子层级；无其他同族入口。
- **权衡**：不新增通用子菜单 Hook（当前仅一个子菜单，避免提前抽象），复用共享 `getMenuItems` 与既有父菜单键盘防线；不改协议/数据模型。
