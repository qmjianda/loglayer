# Design

## 共享键盘/焦点收口

`usePopoverDismiss(onClose)` 统一封装两件容易在每个非 Radix 浮层重复遗漏的行为：

1. **Escape 收口**：返回的 `onKeyDown` 挂在浮层根容器上，聚焦任意子控件（输入框、按钮）时 `Escape` 都能关闭弹层，并在冒泡到 `window` 之前 `preventDefault` + `stopPropagation`，避免触发全局两段式 Escape（清空搜索/收起查找条）或检视台取消选中。
2. **焦点归还**：在首次渲染（`useState` 惰性初始化）时记录 `document.activeElement`，跳过 `body`/`documentElement`；卸载 cleanup 时若目标仍连接在文档中则 `.focus()`。选择首次渲染而非 `useEffect` 记录，是因为输入框 `autoFocus` 会在挂载阶段先改焦点，延迟读取会记成弹层自身输入框。

## 入口扫描结论

全仓扫描 `Escape` / `role="dialog"` / `aria-modal`：
- 四个应用级模态面板与 `InvalidLogFileDialog` 已使用 Radix Dialog（内建 Escape、焦点陷阱与焦点归还）。
- `RemotePathPicker` 已有捕获阶段 Escape 与模态语义；`AddLayerMenu`、`LogViewer` 菜单已有捕获/阻止冒泡。
- `EditorGoToLineWidget` 仅有一个可聚焦输入框，Escape 已有输入框处理。
- 仅 `BookmarkPopover` 与 `SavePresetPopover` 同时存在多个可聚焦控件且只在输入框处理 Escape，作为同族一并修复并抽共享 Hook。

## 风险

- 根容器监听 `Escape` 不拦截其他按键，输入框 Enter 确认/保存语义不变。
- 焦点归还仅在触发元素仍连接时执行，避免触发元素已随切层/切换文件移除时把焦点抛到悬空节点。
