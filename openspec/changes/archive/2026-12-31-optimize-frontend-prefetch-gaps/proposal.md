## Why

`LogViewer.tsx` 主预取 effect 在渲染窗口平移时始终请求完整 `computePrefetchRange` 区间（约 730 行），即使其中 90% 以上行已在 `displayRows` 缓存中；响应后 `applyLineWindow` 又用新解析对象覆盖整个请求区间的每个 `DisplayRow`，导致 `displayLineCache` WeakMap 失效、`React.memo(LogRow)` 失效并重渲染全部可见行。真实前端基线（jsdom/Vitest，25 行平移）：请求 730 行中 705 行（96.58%）已缓存，替换 705 个已有对象，130 个可见 `LogRow` 全部重渲染；浪费带宽、JSON 解析/GC 与渲染 CPU。

## What Changes

- 主预取与渲染窗口对账（reconcile）统一改为基于当前有效缓存的缺口调度：只对 `[prefetchStart, prefetchEnd)` / `[windowStart, windowEnd)` 中实际缺失的连续子区间发起 `readDisplayRows`，完全已覆盖时不发 RPC；多个缺口按连续段分别请求（不跨越已缓存岛屿重复请求），不重复、不遗漏。
- 主预取与 reconcile 共享在途请求区间登记/扣减：在途区间从缺口计算中排除，部分重叠只请求未覆盖余量；请求完成/失败/版本失效时按请求身份释放登记，不改变“已发出在途请求不取消”的既有语义；无写入/无进展通过既有 200ms 重试触发下一轮，部分进展通过新 Map 状态触发剩余缺口补拉，避免无状态变化永不重试与紧循环。
- `DisplayRow` 缓存按数据版本区分有效行与旧版本占位：以同步 `CacheRef`（`rows`/`staleKeys`/`inflight`/`epoch`）为唯一缓存真源，全部清空/写入统一走 helper，移除 render 期 `displayRowsRef.current = displayRows` 覆盖；同一数据版本内已有有效行保持对象引用稳定，缺口请求与合并只写入新请求行，不覆盖已有有效行；数据版本失效（`updateTrigger`/`viewKey`/`layoutRevision`）后旧行继续作为占位显示，新响应替换旧占位以保留“普通计划刷新不清空已渲染行”的既有行为。
- 失效/清空/调度对 React `StrictMode` 双 effect 重放幂等（prev key ref 防重复失效、同步 inflight 登记使重放时缺口差集为空），并保持既有 stale/版本/布局校验、重试定时器、watch 追加/重建、切换文件清空缓存、展开段清空缓存、LRU 裁剪、bounds clamp、首次加载、小文件与大文件行为不变；既有测试断言无需放宽，不改变任何 UI/交互/协议/后端行为，不新增依赖。

## Capabilities

### New Capabilities

- `log-viewer-prefetch-gaps`: 定义前端显示行预取与对账的缺口请求、对象引用稳定、在途去重与版本失效语义，以及可量化性能目标与确定性测试要求。

### Modified Capabilities

- `log-viewer-lazy-loading`: 修改“按需拉取行数据”要求——由“重叠区间允许重复拉取”改为“仅拉取当前有效缓存缺口、完全覆盖不发 RPC、已有有效行不覆盖”，并补充主预取/对账统一缺口调度与引用稳定约束。

## Impact

- 前端：`frontend/src/components/LogViewer.tsx`（预取/对账 effect、缓存版本与在途登记）、`frontend/src/utils/prefetchRange.ts`（缺口/区间扣减纯函数）、`frontend/src/utils/lineWindow.ts`（保留已有引用/仅写入新有效行语义）、相关 `frontend/src/components/LogViewer.*.test.tsx` 与 `frontend/src/utils/*.test.ts`。
- 无协议/生成类型/后端/RPC 变更；不新增依赖；不改动工作区第 1–7 轮既有 Rust/文档/OpenSpec 改动；不升版本、不发布、不归档。
