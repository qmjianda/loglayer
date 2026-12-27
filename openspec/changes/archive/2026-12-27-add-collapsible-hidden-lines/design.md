# Design: 可折叠隐藏日志行

## Context

过滤图层与搜索过滤模式当前通过 `PlanResult.visible` 位图生成“可见行集”：`read_visible_lines` 按可见行序号（visual rank）读取渲染结果，前端 `LogViewer` 以可见行索引作为虚拟滚动坐标。被隐藏的行完全不渲染，用户无法就地查看命中行前后的上下文；改动过滤条件虽可查看上下文但会重算计划、丢失当前浏览/搜索/书签定位。

交互原型验证的目标方案是 VS Code 风格折叠：非开头隐藏段折叠到前一条可见日志（gutter 折叠指示 + 行末 `⋯`），文件开头隐藏段（含全部隐藏）使用紧凑 `⋯` 占位行；展开后在原位置插入淡化上下文行，文本按视口懒加载；不显示隐藏行数等占位文字；所有搜索/跳转/状态栏计数保持原口径，显式跳转到隐藏物理行时自动展开目标段。

关键约束：

- 不破坏既有可见结果语义与缓存键（`PlanResult`、`plan_key`、LRU 计划缓存、导出仅导出可见行）。
- 方案 A：宿主托管显示模型（display rows），前端不自行计算隐藏段/补集位图，避免前后端坐标/展开状态分裂。
- 性能红线：GB 级文件不能物化补集位图或全量隐藏段列表；大文件隐藏段数量/定位必须在 O(N/64) 预处理 + 块内扫描内完成，视口窗口读取为 O(window · log)。
- 交互与 UI 遵循仓库 `DESIGN.md`：语义 Token、明暗主题一致、WCAG AA、`focus-visible`、无 emoji、最小 11px 字号、4px 小圆角。
- 遵循 OpenSpec + ATDD：先写失败验收测试再实现，先红后绿。

## Goals / Non-Goals

**Goals:**

- 宿主维护每文件会话的显示行布局与临时展开状态，提供稳定的显示坐标（display row index）与物理行/可见序号映射。
- 隐藏段判断与定位不物化全量 run 列表或补集位图。
- 折叠控件挂在上一行可见日志，前导/全隐藏使用紧凑占位；展开上下文行淡化、可交互、懒加载。
- 状态栏/搜索 rank/计数不因展开变化；Ctrl+G 与当前行使用物理行号；所有显式跳转自动展开隐藏目标。
- 明暗主题与所有主题预设增加折叠语义色并通过对比度测试。

**Non-Goals:**

- 不把“被哪个图层过滤”的归因显示到折叠控件/上下文行。
- 不持久化展开状态（不写工作区文档、localStorage、缓存）。
- 不新增“全部展开/全部折叠”正式产品按钮（prototype 里的调试操作不进入产品范围；如后续需要可基于同一 toggle 接口扩展）。
- 不改变导出语义：导出仍只包含当前可见行，不包含展开的过滤上下文。
- 不修改过滤/搜索引擎的匹配语义或 `PlanResult` 计划缓存键。

## Decisions

### D1. 显示坐标与行模型（宿主权威）

在 `loglayer-core` 新增 `display` 模块：

- `DisplayState` 持有当前 `PlanResult` 的 `visible` / `visible_len` / `universe`、`HiddenRunIndex`、`BTreeSet<u64>` 展开段起点（按隐藏段起始物理行标识）、按需构建的 `contributions`（只含**贡献显示行的隐藏块**：前导折叠占位 1 行或所有已展开隐藏段各 L 行）、`display_len` 与 `layout_revision`。
- 显示行由两类组成：
  - `DisplayRow::Line { physical, visual_index: Option<u64>, hidden: bool, fold: Option<FoldControl> }`
  - `DisplayRow::FoldPlaceholder { run_start, run_len }`
- 贡献块机制避免全量 run 列表：
  - 非展开且非前导的隐藏段贡献 0 行（不占显示行）；
  - 前导隐藏段折叠贡献 1 行占位，展开贡献 L 行；
  - 已展开非前导隐藏段贡献 L 行。
  - `display_len = visible_len + Σ contribution.rows`。
  - 只有被用户展开的段才进入 `contributions`（规模受交互限制），隐藏段总数/定位来自零段索引。
- 坐标映射：
  - `row_at(display_index)` 用 `contributions`（按 `run_start`/`display_start` 排序）二分判断隐藏块/占位，否则计算 `visual_rank = display_index - extra_rows_before`，经 `visible.select(visual_rank)` 得物理行；通过 `HiddenRunIndex::run_after_visible(physical)` 给可见锚点附加折叠元数据。
  - `reveal_physical(physical)`：若物理行隐藏，先向 `expanded` 插入其所在段起点并重建 contributions，再返回该物理行的显示索引；可见行直接计算显示索引；越界返回空。
  - `reset_for_plan(plan)` 清空展开状态并重建索引，布局修订号递增。
- `fold` 元数据在折叠锚点可见行：`{run_start, run_len, expanded: false|true}`（collapsed 显示 `▸`/行末 `⋯`；expanded 显示 `▾`/无 `⋯`）；前导段展开后首条上下文行也带 `fold`（`expanded: true`）作为折叠入口。展开的非前导段内部上下文行无折叠控件（与原型一致）。

为什么不在前端派生：前端拿不到高效的隐藏段索引与物理坐标权威，且多面板/多标签共享同一文件会话时宿主状态唯一；同时避免把隐藏行数/补集位图为每个文件复制进浏览器。为什么不用补集位图/全量 runs：亿行文件中隐藏段可达数亿，存储与构建不可接受。

### D2. 位图零段块前缀

在 `LineBitmap` 上增加按固定块大小（4096 物理行 = 64 words，对齐 64-bit word 边界）统计/定位零段起点的内部方法：

- 零段（隐藏段）起点定义：`l` 处 bit=0 且（`l==0` 或 `l-1` 处 bit=1）。因此首个 word 的“前一位”视为 1。
- Dense 表示：对每个 word 计算 `starts = !w & ((w << 1) | prev_bit)`（末尾超出 universe 的 bit mask 清零），数 popcount 累积到对应 block；块内定位第 k 个起点时扫描该块最多 64 个 word 并用位扫描取第 k 个置位位。
- Sparse 表示：可见行升序数组中，零段起点为 0（若首可见 >0 或空位图）以及每个 `v[i]+1`（当 `v[i]+1 < next_visible`，末尾 next 为 universe）；构建块计数 O(count + blocks)，定位块内第 k 个起点用二分定位可见索引范围后扫描不超过 4096 个可见项。
- `HiddenRunIndex` 只用 `block_prefix: Vec<u64>`（每块累计起点数，通用 O(universe/4096) 内存）与 `visible: Option<Arc<LineBitmap>>` 保存结构；不保存 run 端列表。查找包含物理行的 run 用 `visible.rank_lt(l)` + `select` 得到前后可见行，O(log/select)。
- 对 `visible = None`（全部可见）或无隐藏段：`run_count=0`，零分配/最小前缀。所有算法在 `display.rs` 测试中与朴素参考实现按随机位图逐一比对。

### D3. 协议与命令语义（增量、类型化）

保持现有 `ReadVisibleLines` / `PhysicalToVisualIndex` / 旧搜索/书签索引命令兼容（供既有插件/测试与导出），新增：

- 结构：`DisplayLayout { displayLen, hiddenRunCount, expandedRunCount, layoutRevision }`；`FoldInfo { runStart, runLen, expanded }`；`DisplayRow` 判别联合（`line` / `fold_placeholder`）；`DisplayRows { rows, sessionId, revision, layout }`。
- 命令/结果：
  - `ReadDisplayRows { fileId, startRow, count, sessionId?, revision?, layoutRevision? }` → `DisplayRows`（携带旧 `layoutRevision` 不匹配返回 Stale；占位行无 `content`）。
  - `SetHiddenRunExpanded { fileId, runStart, expanded }` → `DisplayLayout`（actor 串行执行；非法 runStart 返回 `InvalidInput`；幂等设置不递增布局修订号/不破坏状态）。
  - `RevealPhysicalLine { fileId, physicalIndex }` → `{ displayIndex: i64, layout }`（actor 内原子展开+定位；越界返回 `displayIndex: -1`）。
  - `GetSearchMatchPhysical { fileId, rank }` → `physicalIndex`（`matches` 位图物理行，不再经视觉索引映射）。
  - `GetNearestSearchRankAtPhysical { fileId, physicalIndex, direction }` → `rank`（按物理行顺序在当前匹配前后/循环）。
  - `GetNearestBookmarkPhysical { fileId, physicalIndex, direction }` → `physicalIndex`（按物理书签解析行序，不转可见索引）。
- `FileSnapshot`、`FileWatchStatus` 与 `PipelineFinished` 事件增加 `displayLayout: DisplayLayout`，前端在 `onFileLoaded`/`onPipelineFinished`/watch 提交时原子同步布局；快照与事件使展开计数/显示行数可恢复，也避免 watch 状态与显示行数分裂。
- 协议版本 `RPC_PROTOCOL_VERSION` 递增为 2（新增字段/语义）。前端类型由 `npm run protocol:generate` 生成，`npm run protocol:check` 校验无漂移。
- 命令路由：`SetHiddenRunExpanded` 与 `RevealPhysicalLine` 会变更会话内显示状态，进入单写者 actor；但两者属于视图交互，只读模式（`--read-only`）不拦截。`ReadDisplayRows` 等走无锁读路径，响应携带 session/layout revision 供前端丢弃过期结果。
- 布局变化（展开/折叠/自动展开）递增 `layoutRevision`，并因 `FileSnapshot` 携带布局而递增 `workspace_revision`；不持久化。

### D4. 会话重置与状态生命周期

- `Session` 新增 `display: DisplayState`；新增 `replace_result(Arc<PlanResult>)`：替换 `result` 并调用 `display.reset_for_plan(&result)`。
- 所有会替换 `PlanResult` 的提交点统一调用 `replace_result`：`CommitPlan`（ApplyView/Search）、`CommitEncoding`、`watch::try_commit_refresh`。打开文件时以 `PlanResult::all_visible` 初始化。
- 计划实际变化（新的 `PlanResult` 引用）、编码切换、监视刷新都会重置为全部折叠；单纯的装饰层变更（`SetDecorations` 不替换 result）不重置展开。缓存命中/相同视图重复同步（同一 `Arc<PlanResult>` 引用）保留用户展开状态，避免管线完成后重复 `syncAll` 意外收起已展开段。
- 文件关闭/会话销毁自然丢弃展开；不写任何持久化。

### D5. 前端显示行拉取、缓存与坐标流

- **拉取**：`bridge_client` 新增 `readDisplayRows(fileId, startRow, count, sessionId?, revision?, layoutRevision?)`、`setHiddenRunExpanded`、`revealPhysicalLine`、物理搜索/书签 helper。
- **缓存**：`LogViewer` 把 `bridgedLines: Map<number, LogLine|string>` 改为 `displayRows: Map<number, DisplayRow>`（按显示行索引）；`isCompleteLineWindow`/`applyLineWindow` 复用，占位行是有效非 null 条目。窗口读取、缺口对账、过期数据版本校验沿用现有逻辑；`layoutRevision` 变化时清空缓存并重新拉取（旧布局响应在 `dataVersionRef`/布局检查中丢弃）。
- **props**：`LogViewer.totalLines` 保持为“当前显示行总数”（用于虚拟滚动几何）；新增 `visibleLineCount`（可见结果行数，用于虚拟列宽度/折叠列判定）、`layoutRevision`、`onToggleHiddenRun(runStart, expanded)`、`onDisplayLayoutObserved(layout)`、`onLineClick(displayIndex, physicalIndex?)`。`EditorArea` 传入 `file.displayCount ?? file.lineCount`、`file.lineCount`、`file.layoutRevision`。`FileData` 新增 `displayCount`、`hiddenRunCount`、`expandedRunCount`、`layoutRevision`，由 FileLoaded/ PipelineFinished/ toggle/ reveal 响应更新。
- **渲染**：
  - 真实行继续用 `LogRow`（扩展 `visualIndex`、`hiddenContext`、`fold`、`onToggleFold`）；上下文行保留 `data-log-index` 为显示行索引、`data-physical-index` 便于 E2E；折叠控件点击阻止冒泡并优先于 gutter 书签点击处理。
  - 占位行使用独立 `FoldPlaceholderRow`（DOM class `log-fold-placeholder`，不套用 `.log-row`，避免被计入真实日志行数量/E2E `.log-row` 断言）；支持点击与 Enter/Space，`role="button"`、`aria-label`/`title` 含隐藏行数与物理范围，可见内容仅有 `⋯`。
  - `LogViewerOverlays` 适配 `DisplayRow`，右键复制/书签/JSON 展开从行对象读取物理行号与内容；占位行不打开行操作菜单（在 `handleContextMenu` 中若目标不在真实行内则忽略）。
  - 上下文样式使用 `LOG_VIEWER_COLORS` 新增 Token：`FOLD_CONTEXT_BACKGROUND`、`FOLD_CONTEXT_TEXT`、`FOLD_PLACEHOLDER_BACKGROUND`、`FOLD_CONTROL`、`FOLD_BADGE_BACKGROUND`；深浅主题与 4 个主题预设全部定义。行背景优先级：当前行高亮 > 上下文背景 > 书签/图层行背景；上下文文字默认淡化，高亮时恢复可读。折叠按钮使用 `focus-visible` 轮廓与 pointer 光标，不显示 emoji。
- **展开/折叠点击流**：`LogRow`/`FoldPlaceholderRow` 触发 `onToggleHiddenRun(runStart, next)` → `App` 调用 `setHiddenRunExpanded`；成功后 `applyDisplayLayout(fileId, layout)` 更新 `FileData` 并 `triggerUpdate`；布局变化使 `layoutRevision`/`totalLines` 变化，`LogViewer` 清缓存并重拉当前视口。点击行其他区域/书签/折叠按钮互不误触。
- **跳转路径**：`App` 实现统一 `revealPhysicalAndJump`（调用 `RevealPhysicalLine`、应用布局、若仍为活动文件则 `handleJumpToLine(displayIndex, layout.displayLen, physical)`，以请求序号防止旧跳转覆盖新跳转）。
  - `useSearch`：`getNearestSearchRankAtPhysical` 使用当前物理行（`highlightedPhysical`）；`getSearchMatchPhysical` 返回物理行并写入 per-tab `currentMatchIndex`（已注释为物理行快照）；`findNextSearchMatch` 返回物理行，`App` 再 reveal；`jumpToRank` 返回物理行，`SidebarView`/`App` reveal。F3 等异步隔离 token 保持。
  - `useBookmarkLogic`：接收 `highlightedPhysical`；`getNearestBookmarkPhysical` + `revealPhysicalLine`；设置 `scrollToIndex(displayIndex)`、`highlightedIndex(displayIndex)`、`highlightedPhysical(physical)`，通知布局，150ms 滚动信号复位与乱序保护保留。
  - `useBookmarks.jumpTo`：调用 `revealPhysicalLine`，令牌校验后回调 `(displayIndex, layout, physical)`，App 应用布局并跳转。
  - `useUIState`：新增 `highlightedPhysical` / setter；`handleJumpToLine(index, totalLines, physicalIndex?)` 同时设置显示索引与物理行；切换文件清空两者。
  - `StatusBar`：新增 `hiddenRunCount`，在行数计数旁展示 `隐藏 N 段`（N>0）；当前行使用 `highlightedPhysical + 1`；不展示 display 行数。
  - `EditorGoToLineWidget`：`AppOverlays` 传入 `totalLines = rawCount`（物理行总数）、`currentLine = highlightedPhysical + 1`；确认后调用 `revealPhysicalAndJump`。
  - 书签列表点击（`InspectorBookmarks`）→ `useBookmarks.jumpTo`；工作区搜索结果 / pending CLI 跳转 → `revealPhysicalAndJump`；`onFileLoaded` / `onPipelineFinished` 后逻辑保持。
  - `LogViewer` 行点击：`onLineClick(displayIndex, physicalIndex?)` → App 设置 `highlightedIndex` 与 `highlightedPhysical`；`LogRow` 从缓存行对象提供物理行号。
- **搜索结果面板**：隐藏结果按钮不再 disabled；点击统一走 rank → `jumpToRank`（物理行）→ reveal；tooltip 更新为“该匹配被当前过滤层隐藏，点击将展开所在隐藏段并跳转”。现有管线变化的 reset 行为保留。

### D6. UI / DESIGN.md 规范落地

按 `DESIGN.md`（design-md 语义设计系统）：

- 颜色：深色上下文底 `#181B20`、上下文文字 `#9AA3AE`；浅色上下文底 `#F1F5F9`、文字 `#475569`；占位/控件/徽标使用中性表面叠层（新增 Token 写入 `DESIGN.md` 与 `LOG_VIEWER_COLORS`/presets），并通过 `designSystem.test.ts` 对比度断言（≥4.5:1 正文；控件对比 ≥3:1 目标，实际按 4.5:1 校验更严）。
- 形状与密度：折叠按钮/徽标 4px 圆角、行高内 20px 命中区（日志高密度行高 20–24px 的例外在 DESIGN.md 的 Log Viewer 组件条目中明确）、1px 弱边框、无重阴影/渐变/emoji。
- 交互：hover/active/focus-visible 使用语义 Token；`prefers-reduced-motion` 下无动画；折叠按钮提供 `aria-expanded` 与含隐藏行数/范围的 `aria-label`/`title`，占位行 `role="button"` + tabIndex + Enter/Space。
- 文案：不显示行数/范围/“点击展开”，只保留可访问名称与 tooltip；状态栏中文“隐藏 N 段”。
- `DESIGN.md` 补充 `log-fold-context`、`log-fold-placeholder`、`log-fold-control` 条目及 Log Viewer 组件章节说明。

### D7. 测试与验证策略

- **Red → Green**：先写 Rust 内核/宿主测试与前端关键组件/hook 测试并确认失败，再实现。
- **核心对拍**：对 universe 0、1、63/64、4095/4096/4097、20,000 等边界和随机稀疏/稠密位图，将 `HiddenRunIndex`/`DisplayState` 与朴素参考实现比较 run 数、run 范围、显示行窗口、展开/折叠/物理 reveal 结果。
- **Host 测试**：驱动真实 `WorkspaceHost::execute` / `Session` 验证 `ReadDisplayRows`、`SetHiddenRunExpanded`、`RevealPhysicalLine`、布局修订/过期、计划重置、搜索/书签物理解析；覆盖 read-only 模式放行、非法输入、乱序拒绝、大窗口 clamp。
- **前端 Vitest**：`LogRow` 折叠控件/上下文样式/虚拟号、`FoldPlaceholderRow`、`LogViewer` 懒加载窗口/缓存失效/旧响应丢弃/点击展开、`StatusBar`、`SearchResultsPanel`、`useSearch`/`useBookmarks`/`useBookmarkLogic`/`useUIState` 导航与隔离、design token 对比度。
- **E2E**：新增 Playwright 用例覆盖过滤折叠/展开/前导占位/状态栏口径/Ctrl+G 隐藏物理行/搜索隐藏匹配 F3/书签隐藏跳转；运行相关既有用例确保过滤行数、书签索引、搜索过滤模式不回归。
- **静态门槛**：`cargo test --workspace`、`npm run protocol:check`、`npm run build`、`npm run lint`、`npm test`、`npm run e2e`（视环境）。

## Risks / Trade-offs

- **缓存按显示索引失效**：展开/折叠会清空 `LogViewer` 当前显示行缓存并重拉视口，可能有一瞬骨架占位；换来简单且杜绝索引错位。可后续以物理行键化缓存优化。
- **无全局折叠/展开控制**：长隐藏段展开后锚点滚出视口时需滚回锚点折叠；当前非目标，保留原型“不做额外控制”决策。
- **布局变化递增 workspace_revision**：展开属于临时 UI 状态却改变快照中的 `displayLayout`，因此递增 revision 保持快照一致性；不与持久化写冲突（无 expectedRevision 请求不受影响）。
- **大量展开段贡献表**：`contributions` 仅含已展开段，极端情况下用户逐段展开大量 run 会使贡献表线性增长；仍远小于全量 run 物化，且切换计划即清空。必要时可后续改用按需前缀数据结构。

## Migration Plan

1. 新增内核显示模型与协议类型，保持旧 `ReadVisibleLines`/索引接口不变；前端切换到新显示行接口。
2. 前端与宿主同仓发布；`RPC_PROTOCOL_VERSION` 递增为 2，快照/事件均携带布局，无需迁移持久化数据（展开状态本来不持久化）。
3. 既有过滤/搜索/书签/导出行为保持；无数据格式迁移。

## Open Questions

- 是否需要在后续版本提供“全部折叠/展开”命令或滚动出视口后的悬浮折叠入口（当前不作为本次范围）。
