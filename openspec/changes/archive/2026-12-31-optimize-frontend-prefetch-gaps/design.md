## Context

### 现状代码路径（第 8 轮前端性能问题）

- `frontend/src/components/LogViewer.tsx`
  - 状态：`displayRows: Map<number, DisplayRow>`（L213），`displayRowsRef`（L215-216 每次 render 无条件 `displayRowsRef.current = displayRows`），精确区间去重 refs `lastFetchRef`/`pendingFetchRef`/`lastGapFetchRef`（L217-219），版本/生命周期 `dataVersionRef`/`mountedRef`/`layoutRevisionRef`（L221-224），`fetchVersion`（L151，L310 更新）。
  - `displayLineCache`：`WeakMap<DisplayRow, LogLine>`（L87），`LogRow` 用 `React.memo` 浅比较（`LogRow.tsx:241`）；同一 `DisplayRow` 对象引用稳定是可见行不重渲染的前提。
  - 主预取 effect（L487-596）：`computePrefetchRange(windowStart, windowSize, LOG_VIEWER.PREFETCH_BUFFER=300, totalLines)` 得到约 730-740 行（视口 600px / 行高 20px 时 `visibleRows=30`、`windowBuffer=50`、`windowSize=130`，稳态 `130+2*300=730`）。去重只比较 `start/end` 与 `lastFetchRef`/`pendingFetchRef` 精确相等，不检查 `displayRows` 覆盖；收到响应后 `setDisplayRows(prev => applyLineWindow(prev, lines, start, ...))` 用新解析对象覆盖整个请求区间的每个键。
  - 对账 effect（L598-698）：只对可见窗口 `[windowStart, windowEnd)` 用 `computeMissingRanges(displayRows, ...)` 补第一个缺口；与主预取 effect 仅靠 `pendingFetchRef` 精确包含判断去重，主预取完成后/部分重叠/多缺口时语义脆弱。
  - 失效/重置语义：
    - 数据版本：`updateTrigger`/`viewKey` 变化（L406-411）递增 `dataVersionRef` 并清空 `lastFetchRef`/`pendingFetchRef`/`lastGapFetchRef`，**不清空** `displayRows`（普通计划刷新保留旧行避免闪烁；迟到旧响应按 `requestVersion` 丢弃）。
    - 布局变化（L415-430）：`layoutRevision` 或 `expandedRunCount` 变化递增 `dataVersionRef` 并清空拉取标记；仅 `expandedRunCount` 变化时清空 `displayRows`，普通计划刷新保留旧行。
    - watch（L307-353）：重建（generation 变化）清空 `displayRows` 并回到顶部；追加保留缓存并更新待处理行提示。`viewKey = fileId:sessionId:revision`。
    - 切换 `fileId`/首次挂载（L361-390）：清空 `displayRows`，重置 `lastFetchRef`，恢复/保持滚动位置后重新测量。
    - 拉取结果校验：`!mounted`、`fetchVersion.current !== viewKey`、`dataVersionRef.current !== requestVersion` 丢弃；`result === null` 重置并 `scheduleRetry()`（200ms）；`result.layout.layoutRevision !== layoutRevisionRef.current` 丢弃并通知 `onDisplayLayoutObserved` 或重试；短包/含 null 由 `isCompleteLineWindow` 判定不标记完整；异常重置并重试。
- `frontend/src/utils/prefetchRange.ts`：`computePrefetchRange`（静态对称预取，已 clamp `[0,totalLines)`）、`computeMissingRanges(cached, start, end)`（返回连续缺口段列表，左闭右开，可直接接收 `Map`/`Set`/`Iterable`）。
- `frontend/src/utils/lineWindow.ts`：`mergeLineWindow` 总是复制 Map，按 `start+idx` 跳过 null 写入（覆盖同键已有对象）；`applyLineWindow` 超过 `MAX_CACHED_LINES=5000` 时按请求中心删除距离 `> CACHE_CLEAR_DISTANCE=3000` 的键；`isCompleteLineWindow` 统一完整性判定。
- `frontend/src/hooks/useViewerGeometry.ts`：窗口平移阈值 `windowBuffer * 0.5`（600px 视口下为 25 行），`windowStart` 每次步进 25-50 行，主预取区间随之整体平移相同距离但重复请求整段 730 行。
- `frontend/src/constants.ts`：`PREFETCH_BUFFER=300`、`MAX_CACHED_LINES=5000`、`CACHE_CLEAR_DISTANCE=3000`。
- 应用根节点 `frontend/src/AppRoot.tsx` 使用 `<React.StrictMode>`，因此设计必须考虑开发模式 effect setup→cleanup→setup 重放（当前 `LogViewer` 多个 effect 依赖 ref 通过重复 setup 防止重复副作用，改造后不能破坏该幂等性）。

### 必须保持的既有行为（现有测试断言与规范）

- `LogViewer.displayRows.test.tsx`：
  - 首次调用 `readDisplayRows(fileId, ..., layoutRevision)` 第 6 参数为 `layoutRevision`（L79-108，断言 L105-108）。
  - 响应 layoutRevision 更新时调用 `onDisplayLayoutObserved` 并不写入行（L140-163）。
  - `layoutRevision` 变化必须触发重新拉取（即使缓存已有显示索引行）并渲染新内容（普通刷新不清空旧行但在途期间旧行保留）（L166-216，`toHaveBeenCalledTimes(1)`→`(2)` 断言 L183/L211）。
  - 主请求返回含 null（offset 1/2）时，第二次补拉断言参数 `slice(1,3) === [1,2]`（L286-343，断言 L341）；补拉响应新布局时通知并丢弃（L345-397）。
  - 读取返回 `null` 自动重试并恢复渲染（L469-495，真实 `waitFor timeout 3000`）。
  - 展开段数量未变的计划刷新，在新窗口在途期间旧行保持可见（L496-535）。
  - 切换 `fileId` 重建行缓存并拉取新文件（L536-559）。
- `LogViewer.staleFetch.test.tsx`：`updateTrigger` 0→1 后 `readDisplayRows` 调用次数 1→2（L80-127，断言 L111/L115），旧版本晚到响应不得覆盖新版本行。
- `LogViewer.contextMenu.test.tsx`、`debugPerf`、`layerPlan`、`scrollPerf`、`scrollbars`、`empty`、`selection`：未断言 `readDisplayRows` 参数/次数，仅依赖行渲染/不渲染或空/永不返回 Promise 骨架；需保持。
- `prefetchRange.test.ts` / `computeMissingRanges.test.ts`：`computePrefetchRange` 契约（clamp/小文件/空文件/M=0）与 `computeMissingRanges` 连续缺口段结果不变。
- `lineWindow.test.ts`：跳过 null、保留不在本次响应的键、超过上限按中心裁剪、完整性判定语义不变。
- OpenSpec：`log-viewer-lazy-loading`（拉取失败自动重试、过期响应丢弃、行窗口合并裁剪统一、显示行布局失效）、`preload-optimization`（静态对称预取、在途请求不取消并幂等合并）。

### Phase 1 真实基线（临时 Vitest/jsdom 测试，已清理，不改仓库）

环境：WSL2 Linux `6.6.87.2-microsoft-standard-WSL2`，16 逻辑 CPU，内存 11GiB，Node `v24.24.0`，Vitest `4.1.12`，jsdom 环境。

命令：
```bash
npx vitest run frontend/src/components/__tmp_prefetch_baseline.test.tsx --maxWorkers=1 --reporter=verbose
```
临时测试要点：mock `readDisplayRows` 按 `[start, count)` 返回 DisplayRow；mock `../utils/lineWindow` 包装真实 `applyLineWindow` 统计 `overlapKeys`/`replacedExisting`/`newKeys`；mock `./logViewer/LogRow` 为等效 `React.memo` 组件统计每个 `displayIndex` 渲染次数；mock `clientHeight=600`，`totalLines=10000`，`layoutRevision=7`；延迟响应以在窗口平移渲染稳定后清零计数，再统计响应引起的渲染/替换。

原始结果（临时测试 stdout，已清理）：

```json
BASELINE_SETUP requests=[{"start":0,"count":401},{"start":0,"count":430},{"start":150,"count":730}]

BASELINE_MOVE50 {"request":{"start":200,"count":730},"extraRequestsAfterResponse":0,"apply":{"start":200,"lineCount":730,"prevSize":880,"nextSize":930,"overlapKeys":680,"replacedExisting":680,"newKeys":50,"untouchedExisting":200},"cachedInRequest":680,"missingInRequest":50,"cachedRatio":0.9315068493150684,"replacedRatioOfRequest":0.9315068493150684,"replacedRatioOfCache":0.7727272727272727,"visibleRowsRenderedAfterResponse":130,"visibleRowRenderTotalAfterResponse":130,"renderedIndicesSample":[[500,1],[501,1],[502,1],[503,1],[504,1]]}

BASELINE_MOVE25 {"request":{"start":225,"count":730},"apply":{"start":225,"lineCount":730,"prevSize":930,"nextSize":955,"overlapKeys":705,"replacedExisting":705,"newKeys":25,"untouchedExisting":225},"cachedInRequest":705,"missingInRequest":25,"cachedRatio":0.9657534246575342,"replacedRatioOfRequest":0.9657534246575342,"replacedRatioOfCache":0.7580645161290323,"visibleRowsRenderedAfterResponse":130,"visibleRowRenderTotalAfterResponse":130}
```

解读（原始数字，未推断）：

| 指标 | 稳态窗口平移 50 行 | 稳态窗口平移 25 行 |
|:-----|-----:|-----:|
| 窗口 `windowStart` 变化 | 450 → 500 | 500 → 525 |
| 预取区间（整体请求） | `[200, 930)` 730 行 | `[225, 955)` 730 行 |
| 其中已缓存行数（重叠） | 680（93.15%） | 705（96.58%） |
| 其中实际缺失行数 | 50 | 25 |
| 请求次数 | 1 | 1 |
| 响应后额外请求 | 0 | 0 |
| 响应后已有 `DisplayRow` 替换数 | 680 | 705 |
| 缓存总覆盖（替换前 → 替换后） | 880 → 930 键 | 930 → 955 键 |
| 未被触碰的已有缓存键 | 200 | 225 |
| 可见 `LogRow` 渲染次数（响应引起） | 130（可见行 500-629 全部） | 130（可见行 500-629 全部） |
| 请求中已缓存比例 | 93.15% | 96.58% |

另：首次挂载存在两次初始请求 `[0,401)`（viewportHeight 尚未测量，`visibleRows=1`）与 `[0,430)`（测量后 `visibleRows=30`），当前会重复请求 `[0,400]` 共 401 行；缺口化后第二次只应请求 `[401,430)` 29 行。稳态跳转请求 `[150,880)` 730 行（缓存空/起点边界）。

### 优化目标（Phase 2 同环境同命令复测验收）

- 稳态 50 行平移：请求行数 730 → 50（-93.15%）；25 行平移：730 → 25（-96.58%）；连续滚动累计请求行数相对基线下降 ≥90%。
- 完全覆盖的预取/可见窗口：RPC 请求次数 1（或基线对应请求）→ 0。
- 同一数据版本内已有有效缓存 `DisplayRow` 被响应替换数 680/705 → 0；可见 `LogRow` 因新行位于可见区外而重渲染次数 130 → 0（缺口落在可见区时仅新增/失效行重渲染，且每个受影响显示索引至多 1 次）。
- 首次挂载重复请求 `[0,401)` + `[0,430)` 变为 `[0,401)` + `[401,430)`，总请求行数 831 → 430（-48.3%，后续视口测量增长只补尾部缺口）。
- 不改变任何 UI/交互/协议/后端行为；不新增依赖；不写耗时阈值硬断言单测。

## Goals / Non-Goals

**Goals:**

- 预取与对账只请求当前有效缓存中真正缺失的连续行区间，完全覆盖时不发 RPC；多个缺口按连续段分别请求，不重复不遗漏。
- 主预取与对账统一调度/在途区间登记，消除重叠重复请求与 `pendingFetchRef` 精确匹配脆弱性。
- 同一数据版本内已缓存有效 `DisplayRow` 对象引用稳定，`displayLineCache` 与 `React.memo(LogRow)` 命中；新响应只写入缺口行。
- 严格保持 stale/版本/布局校验、重试、watch 追加/重建、切换文件清空、展开段清空、LRU 裁剪、bounds clamp 与首次加载/小文件/大文件行为。
- 所有缓存写入/清空、失效、调度、重试状态转换有明确不变量与同步 ref 模型，StrictMode 双 effect、同 tick 多响应、乱序、卸载等竞态有确定性测试。
- 以确定性测试（mock bridge 请求参数、引用相等、渲染计数、fake timers）与真实临时基线复测验证；临时测量文件 Phase 1 结束已清理。

**Non-Goals:**

- 不改 `PREFETCH_BUFFER`/窗口大小/虚拟滚动几何，不引入时间防抖/节流，不取消在途请求。
- 不改 `DisplayRow`/RPC 协议/生成类型/后端 `read_display_rows`，不新增依赖。
- 不优化后端或后端缓存；不做前端行渲染器/图层计划改造；不改 UI/交互/无障碍/主题。
- 不把普通计划刷新改成清空缓存，不改变 watch 追加/重建语义，不提前归档或升版本。
- 不触碰工作区第 1–7 轮既有 Rust 改动、`docs/BENCHMARKS.md`、既有 OpenSpec 归档/specs、`access.rs`/`rpc.rs` 或新增的 `crates/loglayer-core/tests/encoding_allocations.rs`。

## Decisions

### 1. 缺口判定：以「当前数据版本的有效缓存键」计算缺口

- 保持 `computePrefetchRange` 与现有 `computeMissingRanges(cached, start, end)` 的导出/签名/行为完全不变（既有测试逐项保留）。
- 在 `prefetchRange.ts` 新增纯函数（精确语义见 Decision 7）：
  - `computeValidMissingRanges(rows: ReadonlyMap<number, unknown>, staleKeys: ReadonlySet<number>, start: number, end: number): Range[]`：有效键 = `rows.has(i) && !staleKeys.has(i)`，返回按索引递增、连续、左闭右开的缺失区间；`from = max(0, start)`、`to = max(0, end)`，`to <= from` 返回 `[]`；不修改输入。
  - `subtractRanges(ranges: readonly Range[], blocked: readonly Range[]): Range[]`：返回 `union(ranges) \ union(blocked)` 的规范化区间（升序、互不重叠、不相邻、无空区间；负值按非负域裁剪/丢弃，不修改输入）。
- 预取区间仍由 `computePrefetchRange(windowStart, windowSize, PREFETCH_BUFFER, totalLines)` 计算并已 clamp 到 `[0,totalLines)`；可见窗口 `[windowStart, windowEnd)` 恒为预取区间子集（`start = max(0, top-M) <= top`，`end = min(total, top+span+M) >= min(total, top+span)`），因此对预取区间做缺口覆盖检查天然包含渲染窗口对账（保留 D2 语义）。
- **消除既有“精确区间去重”**：`lastFetchRef`、`pendingFetchRef`、`lastGapFetchRef` 全部移除；是否请求由有效缓存缺口减去在途区间实时决定。

替代方案对比：

- **A. 仅在主预取 effect 内改用 `computeMissingRanges(displayRows, start, end)`**：改动最小，但主 effect 不依赖 `displayRows`（否则每次缓存更新都会重跑整个主 effect 并在旧实现中重复请求），主响应部分缺口/对账补拉后主 effect 不会重算非可见预取缺口；主预取与 reconcile 两处仍各自维护 `pendingFetchRef`/`lastGapFetchRef`，多缺口与部分重叠时仍可能重复或遗漏。**不选**。
- **B. 缩小 `PREFETCH_BUFFER`（如 300→100 或 50）**：直接降低每段请求行数但降低预取覆盖保证，违背 `preload-optimization`「可视区前后各 M 行已缓存」与快速滚动体验；且不能解决已缓存行对象被覆盖/重渲染。**不选**。
- **C. 仅按需请求缺口 + 统一调度（本方案）**：保留预取 buffer 语义与全部边界，直接消除重复请求/重复写入；复杂度集中在纯函数 + 单个调度 effect + 显式缓存状态机，可测试。**选择**。

### 2. 单一缓存状态机：同步 `CacheRef` + 渲染 `displayRows` state

**核心问题**：现状 L215-216 在每次 render 执行 `displayRowsRef.current = displayRows`。若响应/清空 helper 先改 ref 再 `setDisplayRows(next)`，下一次渲染若仍以 render 时的旧 `displayRows` state 赋值就会把 ref 覆盖回旧 Map。因此改造后**删除 L215-216 的无条件赋值**，ref 只由缓存 mutation helper 修改，render 绝不写 ref。

#### 数据结构

```ts
type Range = { start: number; end: number };

interface InflightRequest {
  id: number;              // 单调递增 request identity，永不复用
  start: number;           // 左闭
  end: number;             // 右开
  epoch: number;           // 发起时 cacheRef.epoch
  version: number;         // 发起时 dataVersionRef.current
  viewKey: string;         // 发起时 fetchVersion.current（fileId:session:revision）
  layoutRevision: number;  // 发起时 layoutRevisionRef.current（传给 RPC）
}

interface CacheState {
  rows: Map<number, DisplayRow>;               // 唯一缓存真源（render 用独立 state 镜像）
  staleKeys: Set<number>;                      // rows 中属于旧数据版本的占位键
  inflight: Map<number, InflightRequest>;      // id -> 在途请求（区间与 guard 元数据）
  nextRequestId: number;                       // 从 1 开始
  epoch: number;                               // 每次 invalidate/clear 递增；旧响应一律失效
}
```

- `const cacheRef = useRef<CacheState>(...)`；`const [displayRows, setDisplayRows] = useState<Map<number, DisplayRow>>(initialRows)`（初始化时两者引用同一空 Map；StrictMode 双 render 只读不写，无副作用）。
- 渲染 JSX、`debugMode` cache size、context menu/click 闭包继续使用 `displayRows` state（正常渲染周期）；全局 keydown（原 L778）改读 `cacheRef.current.rows`（避免 commit 前读旧状态）。删除 `displayRowsRef` 或仅保留只读 getter，不再在 render 赋值。
- 所有 mutation 必须经下列 helper（无任何直接 `setDisplayRows` 调用）：

```ts
function publishRows(next: Map<number, DisplayRow>) {
  cacheRef.current.rows = next;
  setDisplayRows(next); // 传入具体 next（非 updater），多个响应按 ref 最新值顺序合并
}

function clearDisplayRows() { // 清空 + 同步失效在途
  const c = cacheRef.current;
  c.rows = new Map();
  c.staleKeys = new Set();
  c.inflight.clear();
  c.epoch += 1;
  publishRows(c.rows);
}

function invalidateRows() { // 普通刷新：保留 rows 占位，旧键全部 stale
  const c = cacheRef.current;
  c.staleKeys = new Set(c.rows.keys());
  c.inflight.clear();
  c.epoch += 1;
  // 不调用 setDisplayRows：渲染状态不变，旧行继续可见作占位
}

function commitGapResponse(request: InflightRequest, lines: readonly unknown[]) {
  const c = cacheRef.current;
  const { rows, writtenKeys, evictedKeys } = applyGapLineWindow(
    c.rows, lines, request.start, request.end, c.staleKeys,
    Math.floor((request.start + request.end) / 2),
    LOG_VIEWER.MAX_CACHED_LINES, LOG_VIEWER.CACHE_CLEAR_DISTANCE,
  );
  for (const key of writtenKeys) c.staleKeys.delete(key);
  for (const key of evictedKeys) c.staleKeys.delete(key);
  if (writtenKeys.length > 0 && rows !== c.rows) publishRows(rows);
  return { writtenCount: writtenKeys.length, evictedCount: evictedKeys.length };
}
```

- **不变量**：
  1. `cacheRef.current.rows` 始终是逻辑最新缓存；state `displayRows` 是其最近一次已发布镜像；任何时刻可存在短暂滞后，但所有调度/合并/缺口计算只读 `cacheRef.current.rows/staleKeys/inflight/epoch`，绝不读 state 闭包或旧 `displayRows` 变量。
  2. `staleKeys ⊆ rows.keys()`：写入新行/裁剪/清空后立即同步删除 stale 中不在 `rows` 的键；`invalidateRows` 重新令 `staleKeys = rows.keys()`。
  3. `inflight` 中每个条目的 `start < end`；同一 `(epoch, version, viewKey)` 下 `inflight` 区间经扣除后互不重叠（由调度器同步登记保证）。
  4. `epoch` 单调递增；任一条目的 `epoch === cacheRef.current.epoch` 且 `inflight.get(id) === request` 才算当前；旧条目只允许按自身 `id` 身份删除，绝不按区间清除新条目。
  5. 同数据版本内已有有效行（`rows.has(key) && !staleKeys.has(key)`）的对象引用绝不被覆盖；`rows` 仅在 `writtenKeys.length > 0` 时替换并发布，否则保持同一 Map 引用。
  6. 每次 `clearDisplayRows`/`invalidateRows` 都同步清空 `inflight` 并递增 `epoch`；旧响应的完成回调不能阻塞/误删新版本在途登记。

#### 现有全部 `setDisplayRows` 调用点改造清单

| 现位置 | 现有行为 | 改造后调用 |
|:-----|:-----|:-----|
| L321 watch 重建（`rebuilt`） | `setDisplayRows(new Map())` + 回顶/消息 | `clearDisplayRows()`（同步清 rows/stale/inflight/epoch）后保留回顶/消息逻辑 |
| L366 首次挂载（`isFirst`） | `setDisplayRows(new Map())` + 恢复滚动位置 | 初始 state/ref 已为空，无需清空；只恢复滚动位置/测量（StrictMode 重放不二次清空） |
| L373 `fileId`/`scrollKey` 变化 | `setDisplayRows(new Map())` + 保留滚动位置 | `clearDisplayRows()` + 保留滚动位置/重新断言逻辑 |
| L428 `expansionChanged` | `setDisplayRows(new Map())` | `clearDisplayRows()` |
| L558 主预取响应 | `setDisplayRows(prev => applyLineWindow(...))` | 统一调度响应 `commitGapResponse(request, lines)`（必要时 `publishRows`） |
| L667 reconcile 响应 | `setDisplayRows(prev => applyLineWindow(...))` | 合并到同一 `commitGapResponse(request, lines)`；不再存在独立 reconcile setState |

#### 事件操作表（六类事件）

| 事件 | dataVersion | staleKeys | rows (ref + state) | inflight / epoch | 其它既有行为 |
|:-----|:-----|:-----|:-----|:-----|:-----|
| 首次挂载 / 首次 `scrollKey` 初始化 | 保持初值 0（不重复递增） | 空 | 空（初值） | 空 / epoch 0 | 恢复滚动位置、`windowStart=0`、rAF `measureViewport`；StrictMode 重放同 key 不重复清空 |
| `fileId` / `scrollKey` 变化（key 与上次不同） | `viewKey` 变化走下行（`dataVersion++`） | 清空（空集） | **清空**（同步 ref+state） | 清空 / `epoch++`（若同 commit 再触发版本失效则再 `++`，幂等安全） | `windowStart=0`、保持滚动位置、rAF 重断言；同一 commit 调度器读 ref 已是空缓存 → 完整拉取新文件 |
| `updateTrigger` 变化 / `viewKey` 变化（含 watch 追加 revision） | `dataVersion++` | **置为当前 `rows.keys()`**（旧行占位） | **不清空**，保留旧行 | 清空 / `epoch++` | watch 追加的 pending 行提示/自动跟随/回到末尾不变；调度器因 updateTrigger/viewKey 依赖重跑，按新版本有效键为空重拉预取区间；新响应替换 stale 占位，旧响应急剧 guard 丢弃 |
| `layoutRevision` 变化且 `expandedRunCount` 未变（普通计划刷新） | `dataVersion++` | 置为当前 `rows.keys()` | **不清空**，保留旧行 | 清空 / `epoch++` | 既有旧行占位测试保持；调度器因 layoutRevision 依赖重跑 → 请求完整预取区间（新 layoutRevision） |
| `expandedRunCount` 变化（含与 layoutRevision 同时变化） | `dataVersion++` | 清空 | **清空**（同步 ref+state） | 清空 / `epoch++` | 既有折叠/展开索引重排清空语义；调度器因 displayRows 新 Map 触发重拉 |
| watch 重建（generation 变化或 truncate/replace，走 L307 watcher） | 随后 `viewKey` 变化再 `dataVersion++` | 清空 | **清空**（`clearDisplayRows`） | 清空 / `epoch++` | 回顶、`pendingLines=0`、`tailChanged=false`、重建消息（截断/轮转/重新索引）不变 |
| 响应（成功/空/错/layout 不匹配） | 不变 | 成功仅移除写入/裁剪键 | 仅 `writtenKeys>0` 时发布新 Map | 只删除自身 `id` 条目；版本/epoch 失效时条目已被清空不会误删新条目 | 见 Decision 6 guard 顺序与重试收敛 |
| 卸载 | - | - | 保留最后发布状态 | 组件销毁，无新登记 | `mountedRef=false`；`retryTimerRef` cleanup 清除；late 响应不 `setState`/不调度重试 |

**幂等防 StrictMode 重复副作用**：
- `updateTrigger`/`viewKey` 失效 effect 保存 `prevDataKeyRef = useRef({ updateTrigger, viewKey })`；effect 中若两者均与 ref 相同直接返回（首次挂载与 StrictMode 重放均 no-op，不递增 version/epoch、不清空 inflight）；不同则先更新 ref 再执行失效。
- `layoutRevision`/`expandedRunCount` effect 继续用 `lastLayoutRevisionRef`/`lastExpandedRunCountRef`（初值即 props）比较后更新，StrictMode 重放第二次均为 false 直接返回。
- watch layout effect 继续用 `committedViewRef` 比较 `sessionId`/`revision` 早退（同一 session/revision 不重复清空/重建）；重建时仅 generation 变化/既有条件触发一次。
- `fileId`/`scrollKey` effect 用 `prevFileKeyRef = useRef<string | null>(null)` 跟踪 `${fileId ?? ''}|${scrollKey ?? ''}`：首次挂载初始化（不清空，仅恢复滚动位置/测量）；同 key 重放（StrictMode）只跳过清空/位置重置；key 真正变化才 `clearDisplayRows()` + 保留位置 + rAF 重断言。
- 调度 effect 本身不设 cleanup 取消在途请求；StrictMode 重放时第一次 setup 已在 `cacheRef.inflight` 同步登记，第二次 setup 计算缺口后经 `subtractRanges` 得 `[]`，不会重复 RPC。`mountedRef` effect StrictMode false→true 最终为 true，响应在最终挂载期间仍有效；真正卸载保持 false。

### 3. 统一缺口调度 effect + 在途区间登记 + 响应 guard

- 将原主预取 effect（L487-596）与对账 effect（L598-698）合并为单个调度 effect。依赖包含：`displayRows`、`windowStart`、`windowSize`、`fileId`、`totalLines`、`layoutRevision`、`expandedRunCount`（确保 clear 即使 state 相等也能触发，若 clear 后 new Map 引用已保证触发则可省）、`updateTrigger`、`viewKey`、`viewSession`、`viewRevision`、`retryNonce`、`scheduleRetry`。不再依赖旧 `lastFetchRef`/`pendingFetchRef`/`lastGapFetchRef`。
- 调度伪代码：

```ts
useEffect(() => {
  if (!fileId || totalLines === 0) return;
  const cache = cacheRef.current;
  const { start, end } = computePrefetchRange(windowStart, windowSize, LOG_VIEWER.PREFETCH_BUFFER, totalLines);
  if (start >= end) return;

  const gaps = computeValidMissingRanges(cache.rows, cache.staleKeys, start, end);
  if (gaps.length === 0) return;

  const inflightRanges = [...cache.inflight.values()].map(r => ({ start: r.start, end: r.end }));
  const toRequest = subtractRanges(gaps, inflightRanges); // 升序、不重叠、不含在途
  if (toRequest.length === 0) return;

  const requestEpoch = cache.epoch;
  const requestVersion = dataVersionRef.current;
  const requestViewKey = fetchVersion.current; // layout effect 已同步为当前 viewKey
  for (const gap of toRequest) {
    const request: InflightRequest = {
      id: ++cache.nextRequestId, start: gap.start, end: gap.end,
      epoch: requestEpoch, version: requestVersion, viewKey: requestViewKey,
      layoutRevision: layoutRevisionRef.current,
    };
    cache.inflight.set(request.id, request); // 必须在 await 之前同步登记
    void runGapRequest(request);             // 每个连续缺口独立请求；不合并跨岛屿
  }
}, [displayRows, windowStart, windowSize, fileId, totalLines, layoutRevision,
    expandedRunCount, updateTrigger, viewKey, viewSession, viewRevision, retryNonce, scheduleRetry]);
```

- 响应处理伪代码（guard 顺序固定）：

```ts
function isLiveRequest(c: CacheState, r: InflightRequest): boolean {
  return mountedRef.current
    && dataVersionRef.current === r.version
    && fetchVersion.current === r.viewKey
    && c.epoch === r.epoch
    && c.inflight.get(r.id) === r;
}
function releaseIfOwned(c: CacheState, r: InflightRequest) {
  if (c.inflight.get(r.id) === r) c.inflight.delete(r.id);
}

async function runGapRequest(request: InflightRequest) {
  try {
    const result = await readDisplayRows(
      fileId, request.start, request.end - request.start,
      viewSession, viewRevision, request.layoutRevision,
    );
    const c = cacheRef.current;
    if (!isLiveRequest(c, request)) { releaseIfOwned(c, request); return; } // 旧版本/旧 epoch/卸载/已清空：静默丢弃

    if (!result) { // null 响应
      releaseIfOwned(c, request);
      scheduleRetry(); // 200ms 单 timer；fake timers 可验证
      return;
    }
    if (result.layout.layoutRevision !== layoutRevisionRef.current) {
      releaseIfOwned(c, request);
      const observer = layoutObservedRef.current;
      if (observer) observer(result.layout);
      else scheduleRetry();
      return; // 不写缓存、不推进覆盖
    }
    const expected = request.end - request.start;
    const ok = isCompleteLineWindow(result.rows, expected); // 仍用于调试日志分类
    const { writtenCount } = commitGapResponse(request, result.rows);
    releaseIfOwned(c, request);
    logFetchDebug(...); // 仅 _isDebug 门控
    if (writtenCount === 0) {
      // 全 null/空/短包无有效写入/重复有效键跳过：不调用 setDisplayRows，必须由 timer 触发下一轮
      scheduleRetry();
      return;
    }
    // 有进展：commitGapResponse 已 publishRows(new Map) → displayRows state 变化 → 调度 effect 重跑
    // 剩余缺口（部分 null/多缺口）立即按新有效缓存计算；每个成功写入键不再视为缺口，有限收敛
  } catch (e) {
    const c = cacheRef.current;
    releaseIfOwned(c, request);
    if (!isLiveRequest(c, request)) return; // 版本已变/卸载：不记录错误、不重试
    logger.error('LogViewer', 'Failed to fetch display rows:', e);
    scheduleRetry();
  }
}
```

- **响应写入细节**：
  - 成功响应只接受请求区间 `[request.start, request.end)` 内的位置（`start+idx < end`），不覆盖区间外缓存；非 null 且目标键可替换（不存在或 stale）才写入；同版本已有有效键即使出现在响应边界内也跳过并保留原对象引用（防御性）。
  - `commitGapResponse` 先按 `applyGapLineWindow` 算新 `rows`/`writtenKeys`/`evictedKeys`，立即同步 `staleKeys` 删除写入键与驱逐键；仅当 `writtenKeys.length>0` 才 `publishRows(rows)`；无写入保持同一 Map 引用、不 setState。
  - `isCompleteLineWindow` 保留既有语义与测试；响应短包/含 null 不再依赖 `lastFetchRef=-1` 重试，而由实际缺失键在下一轮调度继续补拉；`null` 与全 null/无写入统一 `scheduleRetry()`。
- **重试收敛**：
  - `scheduleRetry` 复用现有 `retryTimerRef` + 200ms timeout + `mountedRef` 检查；同一时刻仅一个 timer（已有 timer 则 no-op）；依赖 `retryNonce` 触发调度重算当前版本缺口；卸载 cleanup 清除 timer。
  - 有进展（`writtenCount>0`）：不设置 timer，state 更新立即驱动下一轮；每轮至少把一个键转为有效缓存，缺口严格减小，有限步完成（不会无限空转）。
  - 无进展（null/异常/全 null/空响应/写入 0）：不 setState；200ms 后 `retryNonce++` 重试；若期间其他响应已补齐缺口，重试时 gaps 为空直接返回零 RPC；若仍缺则按当前缺口请求。不会紧循环、不会因无状态变化永久停摆。
  - 多缺口并行中单个失败只删除自身 inflight 并安排一个全局 retry timer；其他在途请求继续并按各自响应合并；后续 retry 计算缺口时只补仍缺失部分。
  - 版本/布局/切文件/展开/重建/卸载导致请求失效：guard 在 `await` 后首先检查 `isLiveRequest`，失败时只按 request id 释放（若仍归属）后静默返回，不写缓存、不 scheduleRetry、不通知 observer；失效 helper 已同步清空 inflight 并递增 epoch，因此旧响应不会误删新请求的 inflight 条目。

**替代方案对比：**

- **A. 保留两个 effect，各自加缺口计算 + 共享 `inflightRef`**：能工作但两处重复版本/布局/重试/写入逻辑，且用户/对账优先级与合并顺序易产生竞态；维护两份代码易漏改。**不选**。
- **B. 合并缺口为单个跨岛屿大区间请求**：RPC 次数少，但重新请求已缓存中间岛屿，与“只请求缺失行”冲突，且响应覆盖已有有效行需逐个丢弃，浪费带宽/解析并威胁引用稳定。**不选**。
- **C. 串行逐缺口请求（等待一个响应再请求下一个）**：顺序简单但不必要地线性叠加延迟；现有 `preload-optimization` 约定在途请求不取消并行处理；缺口通常 1–2 段，并行 + inflight 扣减足够。**不选**。
- **D. 统一调度 effect + 同步 CacheRef + 在途差集（本方案）**：单一路径计算/登记/请求/响应校验/合并，天然覆盖 reconcile；需显式处理 ref 与 state 同步、StrictMode 幂等和 guard 顺序（已在 Decision 2/3 固化）。**选择**。

### 4. 有效版本缓存与引用稳定：`staleKeys` + `applyGapLineWindow`

- 保留 `displayRows: Map<number, DisplayRow>` 作为渲染状态，不改 `DisplayRow` 形状，不影响 `LogViewerOverlays` 等消费者。
- 失效与占位语义见 Decision 2 事件表：普通 `updateTrigger`/`viewKey`/`layoutRevision` 保留旧行占位并全部标 stale；展开段变化/切文件/重建清空并同步 ref/state/inflight/epoch。旧版本响应因 `epoch`/`version`/`viewKey` 不匹配被丢弃，不能把 stale 键误标为当前有效。
- 响应合并只写缺口行（`applyGapLineWindow` 详见 Decision 7）：同版本已有有效行保留原对象引用；stale 占位键写入新对象并移除 stale；null 不写入且保留 stale/缺失状态（继续为缺口）；未在响应区间内的键/对象引用不变；LRU 裁剪时 `evictedKeys` 同步从 stale 移除；无写入返回同一 Map 不 setState。
- 状态提交使用 `cacheRef.current` 为唯一最新 `prev`，`publishRows(next)` 传入具体 Map（不用 updater 内副作用，StrictMode 安全）；多个异步响应同 tick/乱序时按微任务顺序各自读取最新 ref、写入自己区间、发布对应新 Map，最后一个发布包含所有先前合并结果。
- `lineWindow.ts` 保留旧 `mergeLineWindow`/`applyLineWindow`/`isCompleteLineWindow` 签名与行为（既有测试不变），新增 `applyGapLineWindow` 供 LogViewer 调度器使用。

**替代方案对比：**

- **A. 继续覆盖整个请求区间（现状）**：对象引用全部变化，WeakMap/`React.memo` 失效，已被基线证伪。**不选**。
- **B. 数据版本变化时清空 `displayRows` 强制重拉**：语义简单但违反「普通计划刷新保留已渲染行、避免空白闪烁」既有测试与规范。**不选**。
- **C. 按内容深比较复用旧对象**：需要内容哈希/比较，不能解决重复 RPC/解析/GC；且布局变化时相同文本可能对应不同物理行/折叠元数据，易产生隐性错误。**不选**。
- **D. 有效版本 stale 标记 + 只写缺口行（本方案）**：保留旧行占位直到新版本响应替换，同版本行引用稳定；元数据局部、纯函数可测。**选择**。

### 5. 既有测试与请求序列核对（Q2）

经逐文件 `grep readDisplayRows` + 阅读断言：

| 测试文件 / 断言 | 现有期望 | 新方案下是否变化 | 说明 |
|:-----|:-----|:-----|:-----|
| `LogViewer.displayRows.test.tsx` L105-108 | 首调用 `call[0]='f1'`、`call[5]=7` | 不变 | 首次请求参数/布局修订号保持 |
| 同文件 L140-163 | 响应新布局 → `onDisplayLayoutObserved` 被调用且不渲染旧内容 | 不变 | guard 布局不匹配路径保持 |
| 同文件 L166-216 | `layoutRevision` 7→8：调用次数 `1→2`（L183/L211），新内容渲染 | 不变（需 stale 机制保证） | 普通布局刷新旧行标 stale→新版本重拉；若漏标 stale 该测试会捕获 |
| 同文件 L286-343 | 首请求含 null offset 1/2；补拉调用 `slice(1,3) === [1,2]`（L341） | 不变 | 统一调度器首请求 `[0,100)` 部分写入 98 行，下一轮缺口精确 `[1,3)` 即 `[1,2]`；与旧对账第二调用一致 |
| 同文件 L345-397 | 补拉响应新布局 → 通知并丢弃 | 不变 | 布局验证对所有缺口请求统一生效 |
| 同文件 L469-495 | 首次 `null` 自动重试，恢复后渲染行 | 不变 | `scheduleRetry` 200ms + `retryNonce` 触发重算 |
| 同文件 L496-535 | 普通计划刷新在途期间旧行仍在 DOM | 不变 | stale 占位不清空 rows；新请求 pending 时旧行保留 |
| 同文件 L536-559 | 切换 `fileId` 后存在调用 `call[0]==='f2'` | 不变 | `clearDisplayRows` 同步清 ref + `viewKey`/`fileId` 变化触发新请求 |
| `LogViewer.staleFetch.test.tsx` L80-127 | `updateTrigger` 0→1 后调用次数 1→2（L111/L115）；旧响应晚到不显示 `stale` | 不变 | 版本失效清理旧 inflight/epoch；新请求正常发起；旧响应 guard 丢弃 |
| `LogViewer.contextMenu.test.tsx` 等其余组件测试 | 无调用次数/区间断言；骨架测试永不返回 Promise | 不变 | 首请求保持 pending 时无 state 更新；空文件无请求；横向滚动无重渲染 |
| `prefetchRange.test.ts` / `computeMissingRanges.test.ts` | 既有区间/缺口契约 | 不变 | 旧函数行为不改，只新增辅助函数 |
| `lineWindow.test.ts` | 既有 merge/apply/complete 契约 | 不变 | 旧函数保留，新缺口合并函数新增测试 |

**请求序列变化核对**：
- 既有测试**没有任何断言**期望旧首屏完整重复区间 `[0,401)` 或 `[0,430)`，也没有断言 `readDisplayRows` 每次窗口移动固定 730 行。因此**无需修改任何既有断言**来适配新请求序列；唯一精确区间断言 `[1,2]` 在新调度下完全一致。
- 首屏 mock 视口测试（`mockViewportSize` 在 render 前设置）因 `totalLines` 较小，初始计算与测量后区间相同（例如 totalLines=4/100 时初始与测量后预取区间一致），不会因初始 `viewportHeight=0` 产生额外调用，既有 `toHaveBeenCalledTimes(1/2)` 断言保持精确成立。
- 观察到的首屏 `[0,401)` + `[0,430)` 仅出现在 `totalLines=10000` 的大文件临时基线；Phase 2 验收测试将明确断言第二次请求为 `[401,430)`（或按该场景精确断言），用精确 `(start,count)` 断言而非放宽次数，避免掩盖回归。
- 若既有测试在改造中出现调用次数多于预期（例如 StrictMode/effect 依赖导致重复），必须定位调度/失效幂等根因而非修改既有断言或加 `waitFor` 放宽；设计上通过 `prevDataKeyRef`/`prevFileKeyRef`/`committedViewRef`/inflight 扣减保证不多发。

### 6. 正确性 / 竞态矩阵（含测试方式）

| 场景 | 期望行为 | 关键机制 | 确定性测试（不依赖真实 sleep） |
|:-----|:-----|:-----|:-----|
| 首次加载（缓存空） | 请求完整 clamp 后预取区间一次；viewport 测量后区间增长只请求新增尾部 | 有效缓存空 → 缺口全区间；后续缺口差集 | mock `readDisplayRows` 记录 `(start,count)`；`totalLines=10000` 造 `[0,401)`→`[401,430)` 精确断言 |
| 小文件/底部/顶部 bounds/空文件 | 区间 clamp `[0,totalLines)`；完全覆盖 0 RPC；`totalLines=0` 无请求 | `computePrefetchRange` clamp；`start>=end` 返回 | 表驱动组件测试断言调用次数/区间 |
| 窗口平移完全覆盖 | 0 RPC、0 行写入、0 可见行重渲染 | 有效键全命中 → gaps 空 | 渲染后回滚/重复同窗，`readDisplayRows` 调用次数不变、mock LogRow 计数 0 |
| 窗口平移部分重叠 25/50 行 | 只请求缺失 `[oldEnd, newEnd)` 等/头部缺口；已有引用不变 | 缺口计算 + `applyGapLineWindow` | 延迟响应控制时序；断言 `(start,count)` + 引用 `toBe` + LogRow 渲染计数 |
| 多缺口（null 空洞/缓存岛屿） | 每连续段独立请求；互不重叠、并集为缺失键集；响应乱序不错位 | gaps 逐段 + requestId/区间写入 | mock 首响应含多个 null 洞，记录后续请求区间列表并让 Promise 反序 resolve，断言行内容/键集合 |
| 主预取与对账重复 | 同一时刻相同区间只 1 次请求；部分重叠只补余量 | 统一 effect + `subtractRanges` + 同步 `inflight.set` | 手动 deferred 挂起首次请求 → 触发窗口/缓存变化 → 断言无第二次同区间调用；部分重叠断言余量请求 |
| 多响应同 tick / 乱序 | 各自写入自身区间且合并到最新缓存，不互相覆盖/不重复 | 每次响应读最新 `cacheRef.rows`，`publishRows(next)` 顺序提交 | 两个 deferred 同 tick 先 resolve 后者再前者，断言最终 Map 含两者且正确 |
| 响应 `null`/异常 | 释放自身 inflight、不写缓存、200ms 后重试；其他并行请求不受影响 | guard + `scheduleRetry` 单 timer | `vi.useFakeTimers()`：断言 0ms 无新请求、推进 200ms 发新请求；异常 spy 断言；并行另一请求成功正常写入 |
| 响应短包/含 null（部分空/部分进展） | 非 null 写入并移除 stale；null 保持缺口；后续立即补拉剩余；有进展不设 timer | `applyGapLineWindow` 返回 writtenKeys；`publishRows` 触发 effect | 首响应 `[ok,null,ok,null]`：断言缓存键集合、立即发起剩余缺口请求、无 200ms timer 请求；有限序列最终完整 |
| 全 null / 空数组 / 无有效写入 | 不 setState/不发布新 Map；释放 inflight；定时重试 | `writtenKeys.length===0` → `scheduleRetry` | fake timers：断言未发布渲染、200ms 后重试；若另一并行响应已补齐则 retry 后 0 RPC |
| 布局修订号不匹配 | 不写缓存、不推进覆盖；通知 `onDisplayLayoutObserved`，无 observer 时重试 | guard 检查 `result.layout.layoutRevision !== layoutRevisionRef.current` | 现有两测试 + deferred 断言缓存不含响应行、observer 参数精确 |
| 旧数据版本响应晚到 | 丢弃；不写缓存、不删新版本在途、不阻塞新版本同区间请求 | epoch/version/viewKey/mounted + requestId 释放 | deferred 旧请求；`updateTrigger` 变化立即产生新请求；先 resolve 新再 resolve 旧，断言新内容保留、新 inflight 未被误删、旧响应无写入 |
| `updateTrigger`/普通 `layoutRevision` 刷新 | 旧行保留可见但标 stale；立即重拉全预取区间；新响应替换 stale | `invalidateRows` + displayRows 不变 + deps 触发 | 现有保留占位测试 + 新增内容变化断言（旧内容在 pending 期间可见，新响应后替换） |
| `expandedRunCount` 变化 | 清空 rows/stale/inflight/epoch 并重拉 | `clearDisplayRows` + displayRows 新 Map | 组件测试断言旧行移除、发起新请求、旧在途响应丢弃 |
| 切换 `fileId`/首次挂载 | 清空缓存、恢复/保持滚动；新文件完整拉取；同 commit 不读旧缓存 | 同步 `clearDisplayRows` + ref 唯一真源 | 现有切文件测试 + 延迟旧文件响应验证丢弃；同 commit 首个 f2 请求完整 |
| watch 追加 | 保留提示/自动跟随/回到末尾；按 viewKey 变化刷新 | 既有 watcher + `invalidateRows` | 现有 `回到末尾` 测试 + 断言刷新后旧行占位与新响应 |
| watch 重建 | 清空 rows、回顶、消息、重拉 | `clearDisplayRows` | 新组件测试 generation 变化断言清空/回顶/旧响应丢弃/新请求 |
| 缓存超上限 | 按中心裁剪并同步删除 stale 元数据 | `applyGapLineWindow` 裁剪 + `evictedKeys` | 纯函数单测 + 组件测试构造 >5000/远距键断言裁剪与 stale 清理 |
| 卸载/StrictMode 重放 | 卸载 late 响应无 setState、timer 清理；StrictMode 双 effect 不重复 RPC/写 | `mountedRef` + cleanup；幂等 prev refs + inflight 同步登记 | 组件测试 `unmount()` 后 resolve deferred 断言无 setState/无 timer；`<StrictMode>` 包裹首次加载断言调用次数 1 |
| `scheduleRetry` 多次失败/重放 | 仅一个 timer；200ms 推进只增一次请求；最终成功停止 | `retryTimerRef` null 检查 + cleanup | fake timers 连续触发两次 `scheduleRetry` 场景断言只 1 次请求；成功后的 next 200ms 无新请求 |

### 7. 纯函数精确语义与测试（Q3）

#### `frontend/src/utils/prefetchRange.ts`

- `computePrefetchRange(top, span, M, totalLines)`：**保持不变**；`start=max(0, top-M)`、`end=min(totalLines, top+span+M)`；既有 6 个测试不动。
- `computeMissingRanges(cached, windowStart, windowEnd)`：**保持不变**（签名、Map/Set/Iterable 支持、返回连续左闭右开区间、`start>=end` 空数组）；既有 7 个测试不动。
- 新 `computeValidMissingRanges(rows: ReadonlyMap<number, unknown>, staleKeys: ReadonlySet<number>, start: number, end: number): Range[]`：
  - `from = Math.max(0, start)`，`to = Math.max(0, end)`（整数行索引域；非负裁剪）；`to <= from` → `[]`。
  - 仅 `rows.has(i) && !staleKeys.has(i)` 视为已覆盖；其余（不存在或 stale）缺失。
  - 结果按 i 递增、连续缺失合并为 `{start,end}`，相邻缺失天然同段，互不重叠、无空段；不读/不改 Map/Set；空 rows/空 stale/全 stale/部分 stale/超出缓存范围均按缺失返回。
  - 测试：无 stale（等价 `computeMissingRanges` 对 Map）、有 stale 将键视缺失、空 Map、全命中、单段/多段、首尾边界、`start=end`、`start>end`、负 start/负 end、`staleKeys` 为空 Set/仅含范围外键、不修改输入。
- 新 `subtractRanges(ranges: readonly Range[], blocked: readonly Range[]): Range[]`：
  - 归一化：丢弃 `end <= start`；负坐标裁剪 `start=max(0,start)`、`end=max(0,end)` 后仍无效则丢弃；分别合并（排序、合并重叠/相邻）`ranges` 与 `blocked`；逐段减去 blocked；结果合并相邻（规范化）→ 升序、互不重叠、不相邻、无空区间、无负值；不修改输入。
  - 精确示例：`subtract([{0,10}], [{2,4},{6,8}]) => [{0,2},{4,6},{8,10}]`；`subtract([{0,4},{4,8}], []) => [{0,8}]`；`subtract([{0,10}], [{0,10}]) => []`；`subtract([], [..]) => []`；`subtract([{5,10}], [{0,3}]) => [{5,10}]`；`subtract([{0,5}], [{2,10}]) => [{0,2}]`；越界/负值如 `[{ -3, 2 }]`→`[{0,2}]`，`[{4,4}]`/`[{6,2}]` 丢弃。
  - 测试：表驱动覆盖精确/部分/多区间/相邻/重叠/乱序/空/负值/无效/blocked 覆盖全段、不修改输入、结果排序不重叠且并集性质（可对离散小整数集合做等价断言）。
- 新调度器使用 `subtractRanges(gaps, inflightRanges)`，保证多缺口分别请求、部分重叠只补余量、完全在途跳过。

#### `frontend/src/utils/lineWindow.ts`

- 旧函数 **全部保持签名/行为**：
  - `mergeLineWindow(prev, lines, start)`：返回新 Map、跳过 null、`start+idx` 写入（覆盖同键行为保留以兼容旧测试/调用）；既有测试不动。
  - `applyLineWindow(prev, lines, start, center, maxCached, clearDistance)`：保持合并 + 超 `maxCached` 按 `|key-center|>clearDistance` 删除；既有测试不动。
  - `isCompleteLineWindow(lines, expected)`：保持 `length===expected && 无 null`。
- 新 `applyGapLineWindow<T>(prev: ReadonlyMap<number, T>, lines: readonly unknown[], start: number, end: number, staleKeys: ReadonlySet<number>, center: number, maxCached: number, clearDistance: number): { rows: Map<number, T>; writtenKeys: number[]; evictedKeys: number[] }`：
  - 若 `end <= start` 或 `lines.length === 0`：直接返回 `{ rows: prev as Map, writtenKeys: [], evictedKeys: [] }`（同一引用，不复制）。（参数类型可用 `Map` 以返回兼容同一引用。）
  - 对 `idx=0..lines.length-1`：`key=start+idx`；若 `key >= end` 忽略额外行（请求区间防御裁剪）；`line == null` 跳过（不写入、不改 stale、保留原 entries）。
  - 可替换性：`replaceable = !prev.has(key) || staleKeys.has(key)`（同版本有效已有键不可替换，防御保持引用；stale 占位必须可替换）。仅当 `line != null && replaceable` 写入 `next.set(key, line)` 并记录 `writtenKeys`；同键已有有效行被跳过的情形不记录。若 `writtenKeys.length===0`，返回 `{ rows: prev, writtenKeys: [], evictedKeys: [] }`（同一 Map，不触发渲染；即使响应含 null/重复有效键）。
  - 若存在写入：`next = new Map(prev)` 按上述写入（已有键 `set` 保持其原插入顺序，新键按 idx 升序追加——与旧 `mergeLineWindow` 一致；渲染按显示索引 `get`，不依赖 Map 遍历顺序）；若 `next.size > maxCached`，按与 `applyLineWindow` 完全相同的规则遍历 `next.keys()` 删除 `Math.abs(key - center) > clearDistance` 并收集到 `evictedKeys`（注意先完成写入再裁剪，与旧 apply 顺序一致；裁剪只发生一次）。返回 `{ rows: next, writtenKeys, evictedKeys }`。
  - 调用方（`commitGapResponse`）在发布前从 `staleKeys` 删除 `writtenKeys` 与 `evictedKeys`；未在写入/驱逐集合的 stale 键保持 stale；未在响应区间键保持原引用；`DisplayRow` 对象原样存入不改字段（空行、fold 占位、上下文、segments、rowStyle、visualIndex、hidden 等逐字段保持）。
  - 测试：缺省/空/无效区间返回同 Map；全 null 同 Map；已有有效键 `toBe` 引用不变；stale 键替换为新对象且被记录 writtenKeys；缺失键写入；null 保留 stale/缺失；未请求键引用不变；请求区间外多余行不写入；`Map` 键集合/顺序与旧合并对同一输入（无 stale/无重叠有效键时）等价；裁剪规则与旧 apply 一致（中心保留、远键删除、`writtenKeys` 与 `evictedKeys` 正确、调用方删除 stale 后 `staleKeys ⊆ rows.keys()`）；字段逐字段 `toEqual`；超过 `maxCached` 时一次裁剪。
- **无写入/无进展调度收敛**：`commitGapResponse` 返回 `writtenCount`；`writtenCount===0` 时不 `publishRows`（不 setState、不触发渲染/effect），由 `scheduleRetry()` 200ms 后经 `retryNonce` 依赖重跑调度（或 layout/version/window 变化也会重跑）；`writtenCount>0` 时 `publishRows(next)` 新 Map 引用必然触发调度 effect，立即按剩余缺口发下一轮请求（部分进展有限收敛）；不会出现“返回同 Map 后因无 state 变化永不重试”，也不会在无进展时同步递归/紧循环。测试使用 fake timers 断言时间边界与请求次数，部分进展测试断言无需 timer 即继续且最终停止请求。

### 8. 性能 / 内存 / 测试策略（Q4）

- **性能**：稳态窗口平移只传输/解析缺失行；前端不再为已缓存行创建新对象/新 `LogLine`（WeakMap 命中）、不触发可见 `LogRow` 重渲染；缺口计算 O(预取窗口长度约 730) + `subtractRanges` O(gaps+inflight log n)，不随文件总行数增长；无新增全量数组/位图；无缺口时零 RPC、零 state 更新。
- **内存**：`staleKeys` ≤ `rows.size`（每键最多一个，清空/写入/裁剪同步移除）；`inflight` 与同时在途请求数同阶（通常 1–2，碎片缺口时等于缺口段数）；`CacheRef` O(缓存行 + 在途)；无全局/模块级动态缓存；`displayLineCache` WeakMap 保持，旧 DisplayRow 被替换后可回收。
- **验收矩阵（Phase 2 同环境同 harness 复测）**：

| 场景 | 基线（Phase 1 原始） | Phase 2 验收目标 | 断言方式 |
|:-----|:-----|:-----|:-----|
| 稳态平移 25 行 | 请求 `[225,955)` 730 行（705 已缓存），替换 705 对象，可见重渲染 130 | 只请求 25 行（-96.58%），替换 0，可见区外响应可见重渲染 0 | mock bridge 精确 `(start,count)` + `applyGapLineWindow` written/replaced 计数 + mock LogRow memo 渲染计数 |
| 稳态平移 50 行 | 请求 `[200,930)` 730 行（680 已缓存），替换 680 对象，可见重渲染 130 | 只请求 50 行（-93.15%），替换 0，可见区外响应可见重渲染 0 | 同上 |
| 完全覆盖平移 | 每次 1 次请求 | 0 RPC、0 state 写入 | `readDisplayRows` 调用次数不变 |
| 首次加载/测量增长 | `[0,401)` + `[0,430)`，共 831 请求行 | `[0,401)` + `[401,430)`，共 430 行（-48.3%） | 精确断言两调用 `(start,count)` |
| 引用稳定 | 680/705 已有对象被替换 | 同版本已有有效键替换数 0（引用 `toBe`） | 纯函数/组件引用断言 |
| 正确性回归 | 既有测试绿 | 所有既有测试 + 新测试绿，无 UI/协议/后端变化 | `npm test` 等 |

- **确定性测试（Phase 2 先红后绿）**：
  - 纯函数：`prefetchRange.test.ts` 新 helper 全边界；`lineWindow.test.ts` 旧契约 + 新 `applyGapLineWindow` 引用/字段/裁剪/stale。
  - 组件：新增/扩展 `LogViewer.prefetchGaps.test.tsx`（或扩展 `LogViewer.displayRows.test.tsx`）覆盖第 6 节矩阵：完全覆盖 0 RPC；25/50 行缺失；多缺口分别请求不跨岛屿；在途完全覆盖/部分重叠；部分 null 后剩余缺口重试；首屏视口测量增长只补尾；版本刷新 stale 占位替换；引用稳定/可见区外响应 LogRow 重渲染 0；`updateTrigger`/`viewKey`、`layoutRevision`、expanded、`fileId`、watch append/rebuild、layout mismatch、null/error/short/null-partial、unmount、StrictMode、fake-timer retry/no-loop、LRU 裁剪。全部基于 deferred promise、mock bridge 参数记录、引用 `toBe`、渲染计数、fake timers；不写绝对耗时硬断言。
  - 既有测试断言保持不动，不放宽 `toHaveBeenCalledTimes`/`waitFor` 掩盖回归；若新测试发现既有测试因旧完整区间假设失败，需先核对本审计，确认不存在后再修实现。
- **验证命令（Phase 2）**：`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm test`（相关测试先跑再全量）、`npm run build`；`npm run protocol:check` 可选（本轮不改协议/生成类型，预期无漂移）。e2e 默认不运行：本轮仅前端内存缓存/调度变更，不改后端/协议/构建产物，且 e2e 需要构建/启动宿主+Vite+Playwright 浏览器；若运行环境已就绪可作为额外手工验证（`npm run e2e -- --reuse`），未运行需在最终说明原因。Phase 2 真实复测临时脚本/测试结束删除，原始数字记录到 `docs/BENCHMARKS.md` 最小 append（仅追加新小节，绝不覆盖/格式化既有第 1–7 轮内容）或本轮 `design.md` 复测小节；不修改 Rust 后端/协议/生成类型/依赖/版本，不 touch `access.rs`/`rpc.rs`/既有 OpenSpec，不 commit/不 archive。

### 9. 迁移 / 回滚

- 单次前端内部改动，无数据格式/协议/存储迁移；仅影响 `frontend/src/components/LogViewer.tsx`、`frontend/src/utils/prefetchRange.ts`、`frontend/src/utils/lineWindow.ts` 与对应测试，以及复测记录。回滚即还原上述文件，无后端/工作区数据兼容问题。

## Risks / Trade-offs

- [ref/state 同步失误：render 旧 state 覆盖 ref 或 helper 漏同步] → **删除 render 中对 `displayRowsRef` 的赋值**，所有缓存变更统一走 `publishRows`/`clearDisplayRows`/`invalidateRows`/`commitGapResponse`；调度器只读 `cacheRef`；纯函数测试 + 组件测试覆盖每个调用点。
- [StrictMode setup→cleanup→setup 重复清空/失效导致重复 RPC 或丢弃首请求] → 失效 effect 用 prev key ref 幂等（首挂载/重放 no-op）；watch 用 `committedViewRef`；file/scrollKey 用 `prevFileKeyRef`；调度 effect 在 await 前同步登记 inflight，重放时差集为空；显式 `<StrictMode>` 首次加载测试断言 1 次请求。
- [多异步响应同 tick/乱序、或旧响应误删新 inflight] → requestId 身份释放 + epoch/version/viewKey/mounted guard；每次响应读 `cacheRef.rows` 最新值并同步更新；测试延迟乱序、同 tick resolve、旧请求晚到。
- [版本失效保留旧行占位 vs 新版本重拉的矛盾] → `invalidateRows` 标记 stale 但不发布清空；缺口计算把 stale 视为缺失；新响应写入 stale 键并移除标记；既有 `layoutRevision` 重拉测试与计划刷新保留占位测试共同护栏。
- [无写入（全 null/空）不触发 state 更新导致永不重试；或有进展时无限循环] → 无写入分支显式 `scheduleRetry`（单 200ms timer + `retryNonce` 依赖）；有进展分支必须发布新 Map 且每循环永久新增有效键，有限收敛；fake timers 测试覆盖。
- [首屏初始 viewportHeight=0 造成两次请求的旧行为被误当成回归/宽松放过] → 新测试精确断言 `[0,401)` + `[401,430)`，既有测试断言不受影响；不在旧断言上放宽 waitFor。
- [多碎片缺口产生多 RPC] → 仅按连续缺失段请求，不跨岛屿合并；LRU 裁剪通常保持连续缓存；调试日志记录 gaps/inflight（`_isDebug` 门控 O(1)）；若未来极端碎片实测可另立变更评估合并阈值。
- [调度 effect 依赖 `displayRows` 产生额外执行/渲染] → 无写入不发布 state；有写入后缺口为空不再请求；`LogViewer.scrollPerf`/`layerPlan`/`debugPerf` 等回归；`_isDebug` 关闭零日志开销。
- [缓存裁剪后 stale/inflight 元数据不一致] → `applyGapLineWindow` 返回 `evictedKeys`，commit 同步删除 stale；`inflight` 按请求生命周期释放不受裁剪影响（响应会按当前 rows 重新合并，缺失键可写入）；纯函数断言 `staleKeys ⊆ rows.keys()`。
- [改动范围越界触碰既有第 1–7 轮未提交文件] → 只改 `frontend/src/components/LogViewer.tsx`、`frontend/src/utils/prefetchRange.ts`、`frontend/src/utils/lineWindow.ts`、对应前端测试与必要复测文档/本轮 OpenSpec；不运行全局格式化/不暂存/不提交；不碰 `docs/BENCHMARKS.md` 既有段落、既有 OpenSpec、Rust/协议文件、`access.rs`/`rpc.rs`。

## Adversarial Review（先假设方案会错）

- **反驳 1：如果只用 `displayRows` 判缺口，普通计划刷新（updateTrigger/layoutRevision）缓存未清空就不会重拉。** 证据：现有 `layoutRevision` 7→8 测试要求第 2 次调用；必须引入数据版本有效性（staleKeys），旧行视为占位缺口重拉且渲染占位不闪烁。已纳入 Decision 2/4 与事件表。
- **反驳 2：同 commit 切换文件时调度 effect 读到旧 state Map，会误以为新文件行已缓存。** 证据：React 闭包固定 render state；helper 同步更新 `cacheRef.rows` 且调度器只读 ref；fileId effect 声明在调度 effect 前，`clearDisplayRows` 立即清空 ref。已纳入 Decision 2 与事件表、同 commit 切文件测试。
- **反驳 3：先改 ref 再 `setDisplayRows` 会被下一次 render 的 `displayRowsRef.current = displayRows` 覆盖回旧值。** 证据：明确删除 L215-216 赋值；render 不写 ref；`publishRows` 传具体 next Map，多响应按 ref 最新值合并；所有 6 处 setDisplayRows 统一 helper。已纳入 Decision 2 清单。
- **反驳 4：StrictMode 双 effect 会把首次请求的 inflight 清掉/重复发 RPC，或把 dataVersion 加两次丢弃首响应。** 证据：`AppRoot.tsx` 确有 `<React.StrictMode>`；必须用 prev key ref 让失效 effect 重放 no-op，fileId 同 key 重放不清空，调度 effect inflight 同步登记使重放差集为空。已纳入 Decision 2 幂等与 StrictMode 测试。
- **反驳 5：在途登记只按区间精确相等判断，部分重叠会漏/重复请求。** 证据：`subtractRanges` 规范化差集覆盖部分重叠；requestId 身份释放避免旧响应误删新条目。已纳入 Decision 3/7 与部分重叠测试。
- **反驳 6：响应部分成功（短包/含 null）丢弃整个响应会重拉已成功行；应用后不更新缺口会永久空洞。** 证据：只写非 null 可替换键并移除 stale；剩余缺口由 `writtenCount>0` 发布的 state 触发下一轮；全 null/无进展走 timer；单测覆盖。
- **反驳 7：布局不匹配/旧版本响应若写缓存会污染新布局。** 证据：guard 顺序先 `isLiveRequest`（mounted/version/viewKey/epoch/inflight 身份），再判 layoutRevision；不匹配不写缓存并 observer/retry；现有两布局测试保持绿。
- **反驳 8：移除 `lastFetchRef` 后 `null` 响应不改变 state，effect 不重跑导致永久空白。** 证据：`writtenCount===0` 显式 `scheduleRetry()` 单 timer 200ms 递增 `retryNonce`；fake timers 测试验证；既有 null 重试测试保持。
- **反驳 9：返回同一 Map 不 setState 后，部分进展/无进展归纳不清。** 证据：`writtenCount>0` 必然 `publishRows(next)` 新 Map（即使只写 1 行也 new Map）；`writtenCount===0` 必然 timer；每条路径都有下一轮触发，不存在“无 state 变化也无 timer”的悬挂态。
- **反驳 10：合并语义改变会影响 context menu/折叠占位/空行/segments。** 证据：不改 `DisplayRow` 结构/后端映射；`applyGapLineWindow` 原样存储后端行对象；只跳过 null/已有有效行；字段逐字段测试与既有 contextMenu/displayRows 测试保持。
- **反驳 11：只改前端是否误碰第 1–7 轮既有未提交 Rust/文档/OpenSpec？** 证据：tasks 限定文件范围与验证命令；不运行全局 format/commit；不碰既有 `docs/BENCHMARKS.md` 内容（如追加仅 append 新节）与既有 OpenSpec/Rust 文件。

## Open Questions

- 无阻塞性未知点；实现时按本设计落实 helper 命名/签名细节（保持既有导出与既有测试契约不变，由 Phase 2 单测锁定精确行为）。
