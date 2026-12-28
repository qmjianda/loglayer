# Design

- **根因**：对话框异步回调只按 `busy` 做按钮禁用，未绑定对话框生命周期/检查上下文代次；关闭按钮在 `busy` 期间仍可用，关闭后 promise 继续执行并调用父级回调（打开文件/关闭）或设置活动操作引用后启动轮询。取消路径在 `await cancelInvalidLogConversion` 之后才清空 `activeOperationRef`，关闭时清理路径会再次发送取消。
- **共享防线**：引入 `sessionRef` 作为对话框上下文代次：
  - `handleRequestClose`、卸载 cleanup、`isOpen`/`inspection` 变化的重置 effect 均递增代次（并清理轮询/取消活动操作）。
  - 所有异步回调在 `await` 后校验捕获的 token；过期则不改状态、不调用 `onOpenFile`/`onClose`、不启动轮询。
  - `handleConvert` 过期且 `started.ok && started.operation` 时尽力调用 `cancelInvalidLogConversion(started.operation.operationId)` 收敛后端任务。
  - `handleCancelConversion` 在发请求前清空 `activeOperationRef`；仅当取消失败且 token 仍有效时恢复引用，保证关闭可重试取消且不重复发送已成功的取消。
- **扫描结论**：审计 `frontend/src/components` 与 `frontend/src/hooks` 内异步入口：
  - `RemotePathPicker.loadDirectory` 已有请求序号（`loadRequestRef`）；关闭时虽未失效在途目录请求，但仅更新局部状态/上次路径，登记 P2 候选不扩大本轮。
  - `SearchResultsPanel.loadMore` 有 `seqRef`+重置栅栏；`WorkspaceSearchPanel.runSearch` 有 `AbortController`/`seqRef`；`LogViewer` 行拉取有 `mountedRef`/`viewKey`/`dataVersionRef`；`useBookmarks`/`useSearch`/`useWorkspaceConfig`/`usePluginWidgets` 走 `requestScope`；`useFileWatch` 有 abort；`SettingsPanel.handleClearCache`、`DebugOverlay.refresh` 仅有全局 toast/面板状态更新，不触发打开文件/遗留后端任务；无同族高危遗漏。
- **不改变**：正常路径的请求顺序、进度显示与现有测试语义；`isOpen=false` 初始重置行为；对话框可访问性与布局。
