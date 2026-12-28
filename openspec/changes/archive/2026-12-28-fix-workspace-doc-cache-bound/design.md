# Design

- **根因**：工作区文档内存缓存 `AppState.workspaces: Mutex<HashMap<PathBuf, WorkspaceDoc>>` 只增不减；`with_workspace`（写）与 `read_workspace_doc`（读）都直接 `entry(...).or_insert_with(load_doc)`，没有容量上限与淘汰策略。
- **共享防线**：
  - 新增 `WorkspaceCache { docs, recent: VecDeque<PathBuf>, max_entries }`，唯一入口 `get_or_load(root, load)`：命中时把根移动到最近使用队尾；未命中时加载、插入队尾并在超限时从队首淘汰最久未使用的根。
  - `with_workspace` 与 `read_workspace_doc` 都改走同一 `get_or_load`，保证读/写路径共享同一上限与 LRU 顺序。
  - 缓存只是加速层：所有写操作在 `with_workspace` 内先落盘（失败回滚内存文档），淘汰后重新加载与原有重启恢复语义一致；新插入根位于队尾且上限至少为 1，不会被本轮淘汰。
- **全仓缓存审计**：
  - 宿主：`PlanCache` 字节预算（轮 24 已加条目真实开销核算与淘汰）；`stage_timings` 保留最近 128 条；`ConversionService.operations` 保留最近 64 条（轮 9）；`cache_sources` 仅固定来源键；`pending_opens`/RPC `pending` 随请求完成清理；`sessions` 为显式打开/关闭的活跃会话集合；`time_summaries` 属会话内源派生数据随关闭释放。仅 `workspaces` 无界（本轮修复）。
  - 前端：模块级/实例级缓存 `scrollMemory`(256 LRU)、渲染 `matcherCache`(256 LRU)、`levelMatcherCache`(LRU)、`renderCache`(500 LRU)、`lineWindow`(5000 裁剪)、`workspaceProjection.recentEvents`(50) 与 `useBookmarks` per-file Map（轮 30 随文件关闭失效）均已有界或有生命周期清理。
- **不改变**：`.loglayer/workspace.json` 格式与备份/损坏恢复逻辑、工作区根路径归一化键、只读读取不落盘语义、写失败内存回滚语义。
