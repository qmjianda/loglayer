# log-viewer-prefetch-gaps Specification

## Purpose
TBD - created by archiving change optimize-frontend-prefetch-gaps. Update Purpose after archive.
## Requirements
### Requirement: 预取区间缺口请求与覆盖语义

前端 `LogViewer` SHALL 以确定性 `computePrefetchRange(windowStart, windowSize, PREFETCH_BUFFER, totalLines)` 计算当前预取区间后，仅对当前有效行缓存中实际缺失的连续行区间发起 `readDisplayRows` 请求；主预取与渲染窗口对账 MUST 共用同一缺口覆盖率计算与请求调度路径。已有有效缓存覆盖整个预取区间时 MUST NOT 发起 RPC。区间计算 MUST 保持既有 bounds 截断（`start >= 0`、`end <= totalLines`、空区间不请求）。

#### Scenario: 完全已覆盖不发 RPC

- **WHEN** 当前有效缓存已包含 `[prefetchStart, prefetchEnd)` 的每一行（例如向已缓存区域内小幅回滚或重复触发同一窗口）
- **THEN** 缺口列表为空
- **AND** 不发起任何 `readDisplayRows` 请求，不写入任何缓存行，不改变已有 `DisplayRow` 对象引用

#### Scenario: 部分覆盖只请求缺失连续区间

- **WHEN** 窗口平移后新的预取区间 `[prefetchStart, prefetchEnd)` 与有效缓存部分重叠（例如缓存覆盖 `[a, b)`、新预取区间为 `[c, d)` 且 `a <= c < b < d`）
- **THEN** 只请求缺失的 `[b, d)`，请求起点与行数精确等于该缺口
- **AND** 不重复请求 `[c, b)` 中已缓存有效行，也不遗漏 `[b, d)` 中任何一行
- **AND** 向左/向上平移时只请求新区间前端的缺失行

#### Scenario: 多个缺口按连续段分别请求，不重复不遗漏

- **WHEN** 预取区间内存在多个不连续的缺失段（例如缓存岛屿之间或含 null 空洞的多个缺口）
- **THEN** 每个连续缺口段分别发起独立请求，各请求区间互不重叠且并集恰好等于该预取区间的完整缺失键集合
- **AND** 不以跨已缓存岛屿的单个大区间请求重复拉取已缓存有效行
- **AND** 各缺口响应乱序返回后仍按各自请求起点正确写入对应行号，不与其他缺口错位或重复覆盖

#### Scenario: 首次加载、空缓存、小文件与 bounds 截断

- **WHEN** 首次加载或缓存为空，且文件行数为 `N`
- **THEN** 请求覆盖 `[max(0, windowStart - PREFETCH_BUFFER), min(N, windowStart + windowSize + PREFETCH_BUFFER))` 的全部行
- **AND** 当文件较小使预取区间 clamp 为 `[0, N)` 时只请求一次 `[0, N)`，之后该文件窗口平移若已完全覆盖不再发请求
- **AND** `totalLines == 0` 或计算区间满足 `start >= end` 时不发请求
- **AND** 若窗口测量使预取区间扩展（例如初始 viewport 尚未测量导致区间由小变大），后续只请求扩展后的缺失尾部而非重复请求已有前缀

#### Scenario: 首屏视口测量增长只补尾部缺口

- **WHEN** 大文件（如 `totalLines=10000`）首次挂载时初始 `viewportHeight=0` 触发 `[0,401)` 请求，随后测量为 600px 使预取区间扩展为 `[0,430)`
- **THEN** 第二次请求精确为 `[401,430)`（29 行），不再重复请求 `[0,401)`
- **AND** 首屏总请求行数由基线的 831 行降为 430 行；既有小文件/`totalLines=4/100` 场景因初始与测量后区间一致，首屏调用次数与既有断言保持不变

#### Scenario: 在途请求不取消且无进展时按既有策略重试

- **WHEN** 窗口再次平移产生新的缺口，而已有请求仍在途
- **THEN** 不取消已发出的在途请求，其响应仍按请求区间合并
- **AND** 新缺口计算扣除在途区间后只请求未覆盖部分

### Requirement: 主预取与渲染窗口对账统一调度及在途去重

主预取与渲染窗口缺口对账（reconcile）MUST 由统一的缺口调度路径处理，共享在途请求区间登记与扣减；同一（或部分重叠）区间在同一时刻 MUST NOT 被重复请求。失败、空响应、短包/含 null 以及布局过期响应 MUST 保持既有自动重试、丢弃与通知语义，且单个缺口失败 MUST NOT 破坏其他在途缺口的合并。

#### Scenario: 主预取在途时对账不重复请求同一区间

- **WHEN** 当前可视/渲染窗口存在缺口，而相同缺口已由主预取请求登记为在途
- **THEN** 对账路径扣除在途区间后不发起第二次相同请求
- **AND** 在途主请求响应后，缺口被覆盖，不产生额外补拉请求

#### Scenario: 在途区间部分重叠只补余量

- **WHEN** 在途区间为 `[100, 200)`，新的缺口需求为 `[150, 250)`
- **THEN** 仅请求未在途的 `[200, 250)`
- **AND** 原 `[100, 200)` 在途登记保持有效，两请求返回后各自合并对应行

#### Scenario: null/短包/异常保持缺口并自动重试

- **WHEN** 某缺口请求返回 `null`、抛出异常、全为 null 或长度不足/含 null 的子集
- **THEN** 非 null 行按 `start + idx` 正确写入缓存，对应键从 stale/缺口集合移除
- **AND** null/缺失位置不写入缓存，仍保留为缺口；全无进展或请求失败时保留在途释放并按既有 `scheduleRetry` 延迟重试（同一时刻仅一个 200ms timer，已有 timer 不重复创建）
- **AND** 其他并行在途缺口的登记与响应合并不受该失败影响

#### Scenario: 部分进展立即续补，无进展不永久停摆也不紧循环

- **WHEN** 缺口响应部分成功（例如 `[ok, null, ok, null]` 写入 2 行仍有剩余缺口），或响应全 null/空数组/无任何可替换写入，或并发另一响应已覆盖该缺口
- **THEN** 部分进展时发布包含新写入行的新 Map，立即由调度重算剩余缺口并继续补拉（每轮至少永久新增 1 个有效键，有限收敛），不依赖 timer
- **AND** 无进展时不发布新 Map、不触发渲染，保留在途释放并安排 200ms 重试；重试时若缺口已被其他响应补齐则不发起 RPC
- **AND** 连续全 null/失败不会形成同步递归、紧循环或同时多个 retry timer

#### Scenario: 响应布局过期/版本过期与卸载丢弃

- **WHEN** 缺口响应返回时 `layout.layoutRevision` 与当前 `layoutRevisionRef` 不一致，或组件已卸载、`viewKey`/数据版本已变化
- **THEN** 不写入当前显示行缓存、不把该区间视为已覆盖
- **AND** 布局不匹配时按既有行为调用 `onDisplayLayoutObserved(result.layout)`（无 observer 时安排重试）
- **AND** 旧版本迟到响应不能误删新版本在途区间登记或阻塞新版本重新请求同一行区间

### Requirement: 有效版本缓存与 DisplayRow 对象引用稳定

前端显示行缓存 MUST 区分当前数据版本的有效行与旧版本占位行：同一数据版本内已缓存有效 `DisplayRow` 对象引用 MUST 保持稳定，响应合并 MUST 只写入本次实际请求的缺失/stale 行的键，不得覆盖未在本次缺口请求中的已有有效行对象（防御性检查即使响应区间意外重叠也保留已有有效行引用）。显示行按 `displayIndex` 的顺序/对位、空行/折叠占位、`segments`、`rowStyle`、`visualIndex`、`hidden`、`fold` 等字段 MUST 与直接按原逻辑写入完整响应一致。

#### Scenario: 已缓存行对象引用在缺口响应后保持稳定

- **WHEN** 窗口平移后仅请求并返回预取区间尾部/头部的新增缺口行，而可见/已缓存的其他行未在请求区间内
- **THEN** 这些未在缺口中的缓存行键仍指向合并前的同一 `DisplayRow` 对象引用（引用相等断言成立）
- **AND** `displayLineCache` 对同一 `DisplayRow` 命中同一 `LogLine` 适配对象，`React.memo(LogRow)` 不因响应对象替换而重渲染这些行
- **AND** 仅新写入的缺口行产生新 `DisplayRow` 对象；若响应未产生任何非 null 写入，状态 Map 保持同一引用且不触发无意义渲染

#### Scenario: 多缺口与空行占位逐字段一致

- **WHEN** 缺口响应包含真实日志行、折叠占位行（`fold_placeholder`）、上下文行、空内容行及带 `segments`/`rowStyle` 的行
- **THEN** 每个非 null 行按 `start + idx` 写入正确显示索引，字段值逐字段等于响应中的行对象
- **AND** 已有缓存中的折叠占位/上下文/样式字段不被重写或丢失，缺口前后未请求区域仍保持原顺序与内容
- **AND** null 位置不写入缓存且继续视为缺口

#### Scenario: 数据版本/布局变化保留占位并重拉替换

- **WHEN** `updateTrigger` 或 `viewKey` 变化、或 `layoutRevision` 变化但展开段数量未变化（普通计划刷新）
- **THEN** 既有显示行继续保留用于渲染占位（不因刷新清空为空白），但被标记为旧数据版本 stale，不再视为当前有效覆盖
- **AND** 调度器按当前缺口计算重新请求预取区间，新版本响应到达后替换对应 stale 占位行；旧版本迟到响应仍被丢弃
- **AND** 展开段数量变化、切换 `fileId`/首次挂载、watch 重建（truncate/replace/重新索引）时清空显示行缓存并同步重置有效/stale/在途状态，保留既有滚动位置恢复与重建提示行为
- **AND** watch 追加场景保持既有缓存保留、待处理行提示、自动跟随与回到末尾按钮行为

#### Scenario: 缓存裁剪同步清理元数据

- **WHEN** 合并后缓存条目数超过 `MAX_CACHED_LINES` 并按本次请求中心裁剪距离大于 `CACHE_CLEAR_DISTANCE` 的键
- **THEN** 淘汰规则与既有 `applyLineWindow` 一致，中心附近行保留
- **AND** 被淘汰键不再计入有效缓存或 stale 集合，后续窗口需要时作为缺口重新请求

#### Scenario: 同版本已有有效键防御不覆盖与区间外不写入

- **WHEN** 缺口响应位置中出现当前数据版本已有有效键（防御性重复/重叠情形），或响应长度超出请求区间 `[start, end)`
- **THEN** 已有有效键保持原对象引用且不写入、不计入写入键；超出请求区间的行被忽略，不覆盖区间外缓存
- **AND** 未写入任何可替换非 null 行时返回同一 Map 引用、不触发渲染，并按无进展重试策略处理

### Requirement: 同步缓存状态机与 StrictMode/乱序响应幂等

前端显示行缓存 MUST 以同步可读的单一缓存状态（`rows`/`staleKeys`/`inflight`/`epoch`）作为调度、缺口计算与合并的唯一真源，渲染 state 仅作镜像；不得在 render 中以 state 闭包覆盖同步 ref。所有缓存清空/写入/失效 MUST 统一经 helper 同步更新 `rows`、`staleKeys`、在途登记、epoch 与渲染 state；失效/清空操作在 React `StrictMode` effect 重放时 MUST 幂等，不重复递增版本/清空在途/发起重复 RPC。组件卸载后迟到响应 MUST 静默丢弃，不 setState、不调度重试。

#### Scenario: render 不覆盖同步缓存与所有写入点统一

- **WHEN** 响应/清空 helper 更新同步缓存并调用 `setDisplayRows(next)`，随后发生因旧渲染或并发更新触发的 render/effect
- **THEN** render 不重新用旧 state 覆盖缓存 ref；调度器、keydown 等读取最新同步 `rows`
- **AND** watch 重建、`fileId`/`scrollKey` 切换、`expandedRunCount` 变化走清空 helper（同步空 rows/stale/inflight/epoch），`updateTrigger`/`viewKey`/普通 `layoutRevision` 变化走只标 stale 占位 helper（不清空 rows，清空 inflight 并递增 epoch），响应写入统一经缺口合并 helper

#### Scenario: StrictMode 双 effect 重放不重复请求

- **WHEN** `LogViewer` 挂载于 `<React.StrictMode>`（开发模式 effect setup→cleanup→setup 重放）并首次加载数据
- **THEN** 版本/布局/文件/watch 失效 effect 通过上次值 ref 比较判定同值重放为 no-op，不重复递增 `dataVersion`/epoch、不清空首次请求的在途登记
- **AND** 调度 effect 在 `await` 前同步登记在途区间，重放时缺口减去在途区间为空，不发起重复首次 RPC（总调用次数 1）

#### Scenario: 同 tick/乱序响应与旧响应不误删新在途

- **WHEN** 多个缺口 deferred 响应在同一 tick 或乱序 resolve；或版本失效后旧请求晚到且新版本已登记同一区间请求
- **THEN** 每个成功响应基于最新同步缓存合并自身区间并发布包含所有先前写入的新 Map，不互相覆盖丢失
- **AND** 旧版本/旧 epoch/卸载响应被静默丢弃（不写缓存、不重试），只按自身 request id 身份释放，不误删新版本同区间在途登记，不阻塞新版本重新请求

#### Scenario: 卸载清理 timer 且迟到响应无副作用

- **WHEN** 存在待触发 200ms retry timer 或在途请求时组件卸载，随后请求 resolve/reject 或 timer 到期
- **THEN** 卸载 cleanup 清除 retry timer；迟到响应因 `mountedRef=false` 被丢弃，不调用 setState、不记录错误重试、不发起新请求

### Requirement: 协议、UI 与依赖兼容边界

本轮优化 MUST 仅改变前端行预取/合并的请求与缓存效率，不改变任何可见 UI/交互、无障碍语义、RPC 命令/字段/错误码、`DisplayRow` 协议结构、后端行为或依赖集合。

#### Scenario: 行为与接口保持兼容

- **WHEN** 运行既有 `LogViewer` 组件测试、工具函数测试与前端类型/协议校验
- **THEN** 行点击/双击/右键菜单/书签/折叠/选择/搜索/图层渲染/滚动几何/监视提示等既有测试断言全部保持通过
- **AND** 既有精确断言保持不变且不得放宽：缺口补拉第二调用 `(start=1,count=2)`；`layoutRevision` 变化调用次数 `1→2` 且新内容渲染；`updateTrigger` 变化调用次数 `1→2` 且旧响应丢弃；普通刷新 pending 期间旧行保留；切换 `fileId` 拉取新文件；`computePrefetchRange`/`computeMissingRanges`/`lineWindow` 既有契约测试保持通过
- **AND** `readDisplayRows` 调用签名（fileId, startRow, count, sessionId, revision, layoutRevision）及返回处理不变，不新增或修改协议字段/生成类型，不新增依赖
- **AND** 不修改后端与无关既有未提交文件，不升版本、不发布、不归档

### Requirement: 性能目标与确定性验证

在保持上述语义不变的前提下，稳态窗口平移的 RPC 请求行数 MUST 相对当前完整区间请求基线显著下降（常规连续滚动累计请求行数下降 ≥90%，完全覆盖时不发请求），且同一数据版本内已缓存有效 `DisplayRow` 不再被缺口响应替换、未受影响可见行不再重渲染。验收 MUST 使用确定性请求参数/引用/渲染计数测试与真实临时基线复测记录原始数字，不得以脆弱绝对耗时作为常规单测硬断言。

#### Scenario: 窗口平移只请求缺失行并保持引用

- **WHEN** 在固定 mock 视口与行数据（如 `totalLines=10000`、`clientHeight=600`、行高 20、稳态预取区间 730 行）下，窗口平移 25 行或 50 行并返回延迟缺口响应
- **THEN** 25 行平移只发起 1 次 25 行的缺口请求（基线为 730 行），50 行平移只发起 1 次 50 行的缺口请求（基线为 730 行）
- **AND** 同一数据版本内已缓存行对象替换数为 0（基线 705/680 个对象被替换），新行位于可见区外时可见 `LogRow` 重渲染次数为 0（基线 130）
- **AND** 完全覆盖的后续平移发起 0 次 RPC（基线每次平移 1 次）
- **AND** 首次加载视口测量增长场景从基线 `[0,401)`+`[0,430)` 共 831 行变为 `[0,401)`+`[401,430)` 共 430 行
- **AND** 连续滚动累计请求行数相对基线下降 ≥90%，请求/替换/渲染计数验收不依赖绝对耗时断言

#### Scenario: 测试确定性且不依赖耗时断言

- **WHEN** 运行新增/修改的前端单测验证缺口请求、在途去重、引用稳定与版本/布局/watch/切文件语义
- **THEN** 断言基于 mock bridge 记录的确切 `(start, count)`/调用次数、对象引用相等（`toBe`/WeakMap 身份）、渲染计数及 `Map` 内容逐字段比较；重试/StrictMode/乱序/卸载使用手动 deferred Promise 与 fake timers 确定性推进
- **AND** 不使用 `setTimeout` 绝对耗时阈值或易抖动性能断言；真实性能基线复测使用临时脚本/测试并记录原始数字到 `docs/BENCHMARKS.md` 最小 append（保留既有内容）或 `design.md`，复测结束后清理临时脚本/测试，不向仓库提交临时 fixture 或大文件

