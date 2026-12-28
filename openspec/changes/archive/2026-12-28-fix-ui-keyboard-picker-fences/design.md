# Design

- **根因**：
  1. `JsonTreeView` 的 `TreeNode` 将子节点 `role="group"` 嵌套在父 `role="treeitem"` 内部，父节点 `onKeyDown` 只排除 `button` 目标，未判断 `event.target === event.currentTarget`；React 合成事件冒泡导致内层节点的 Enter/Space/Arrow 键同时触发所有祖先节点的展开/折叠。
  2. `RemotePathPicker` 的 `loadDirectory` 以 `loadRequestRef` 防止旧请求覆盖新请求，但 effect 没有 cleanup；关闭/卸载不会递增序号，迟到响应仍通过 `requestId === loadRequestRef.current` 校验并调用 `writeString(remotePickerLastPath)`，覆盖用户上次路径记忆。
- **共享防线**：
  - `utils/keyboard.ts` 新增 `isSelfTargetedEvent(event)` 并让既有 `handleActivationKey` 复用；`JsonTreeView` 键盘处理器首行校验，后续新增树/嵌套交互容器使用同一判断。
  - `RemotePathPicker` 打开 effect 的 cleanup 统一递增 `loadRequestRef`（覆盖关闭、卸载与依赖变化），非打开分支复位 `loading/error`；`loadDirectory` 的成功/失败/finally/持久化全部在既有 requestId 校验之后。
- **全仓扫描结论**：
  - `FileTree`、`LayersPanel` 的 `treeitem` 与子项为兄弟节点（非嵌套 DOM），键盘处理器另有 `closest('button'/input)` 守卫，不存在祖先冒泡；其余 `role="button"` 容器（SectionHeader/UnifiedPanel/InspectorBookmarks 等）统一走 `handleActivationKey`（已含 target 守卫）；`FoldPlaceholderRow` 为叶子节点；弹层容器层面的 Escape 拦截（`usePopoverDismiss`/RemotePathPicker window capture）为有意设计。
  - 其他异步浮层/选择器：`InvalidLogFileDialog` 已有会话代次（上一轮）；`SearchResultsPanel.loadMore` 有 `seqRef`；`WorkspaceSearchPanel.runSearch` 有 AbortController/seqRef；`LogViewer` 有 mounted/viewKey/dataVersion 栅栏；`useBookmarks`/`useSearch`/`useWorkspaceConfig`/`usePluginWidgets` 走 requestScope；`DebugOverlay.refresh` 仅更新自身诊断状态、不写持久化或驱动文件打开，登记为 P2 候选（补齐过期响应栅栏与全量缓存/面板展示）。
- **不改变**：正常展开/折叠、复制值与请求顺序语义；`RemotePathPicker` 正常加载目录、路径记忆、Escape/焦点归还行为。
