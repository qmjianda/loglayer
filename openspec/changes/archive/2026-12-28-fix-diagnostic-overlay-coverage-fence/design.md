# Design

- **根因**：
  1. 诊断浮层的数据绑定是“手写子集”：缓存来源硬编码 `[pipeline, search]`、面板状态只读 `selectActiveTab`、事件流只写本地占位，与宿主已提供的完整 `DiagnosticsReport` 以及既有 `workspaceProjection` 单一事件投影脱节，违反 `observability` 的展示要求。
  2. `refresh` 直接 `await getDiagnostics()` 后 `setDiag`，没有请求序号/生命周期栅栏；轮询与手动刷新可乱序覆盖，关闭/卸载后在途响应仍写状态；失败分支空 `catch` 导致错误不可见。
- **共享防线**：
  - `workspaceProjection` 在唯一事件入口 `applyEvent`（已按 sequence/revision 过滤）内追加 `recentEvents` 有界摘要；`summarizeRpcEvent` 集中映射所有事件类型并忽略高频 `operationProgress`，保证重复/过期事件天然不进入事件流、内存有界。
  - `DebugOverlay` 使用 `requestSeqRef` 作为请求代次：每次 `refresh` 递增并只在仍为最新时提交结果/错误/结束刷新；可见 effect cleanup 与隐藏复位均递增代次并使旧快照失效，覆盖关闭、卸载、轮询/手动并发与重新打开。
- **全仓扫描结论**：
  - `rg "getDiagnostics|DiagnosticsReport|DebugOverlay"`：仅 `DebugOverlay` 消费诊断报告；`SettingsPanel.handleClearCache` 仅本地 toast/状态。
  - 其他异步刷新组件：`InvalidLogFileDialog`/`RemotePathPicker` 已有会话/请求代次栅栏（轮25/26），`SearchResultsPanel`/`WorkspaceSearchPanel`/`LogViewer`/`useBookmarks`/`useSearch` 有各自的 seq/Abort/requestScope；`DebugOverlay` 为剩余无栅栏的异步刷新入口，本轮统一补齐。
  - `workspaceProjection` 为所有 RPC 事件的单一投影入口，新增事件摘要不改变既有事件过滤/状态语义。
- **不改变**：RPC 协议/后端诊断字段、正常轮询 3s 间隔、隐藏时不渲染/不轮询、Radix 模态语义与 Escape/焦点归还。
