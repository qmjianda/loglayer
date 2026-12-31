# sorted-line-batch-reads Specification

## Purpose
TBD - created by archiving change optimize-sorted-line-reads. Update Purpose after archive.
## Requirements
### Requirement: 核心稀疏物理行批量读取接口与逐行读取逐项等价

`crates/loglayer-core/src/source.rs::SourceFile` MUST 新增一个只读（`&self`）物理行批量读取接口（planning 命名 `read_physical_lines(&self, lines: &[u64]) -> Vec<Option<String>>`），按输入顺序返回与逐项调用 `read_physical(lines[i])` 逐项完全一致的结果：每项存在性（`Some`/`None`）与返回字符串逐字节相同。接口 MUST 复用现有 `RawLineIter`/`find_break` 与 `decode_line`（`line_content_bytes`→去 CR→按编码解码）而不是复制行切分/解码逻辑；MUST 定义并保持以下行为：输出长度恒等于输入长度；空列表返回空且不读取行索引/数据；越界行（`line >= line_count`，含空源、仅 BOM 源、`line == line_count`）对应位置为 `None`；重复索引对应位置返回相同内容且重复项不重复 `locate`/解码；乱序/降序输入仍按输入顺序输出；不得因批量读取改变任何行内容、解码、BOM 跳过、CR 清除、行内 LF、编码转换或末尾无换行语义；不得对整文件复制或缓存行内容。

#### Scenario: 输入顺序、重复、乱序、越界与空列表语义

- **WHEN** 以空列表、单行、严格升序、严格降序、随机乱序、含重复索引（相邻与跨位置）、含 `line_count - 1`/`line_count`/`line_count + 1`/`u64::MAX` 越界与合法索引混合的列表调用 `read_physical_lines`
- **THEN** 返回 `Vec` 长度逐次等于输入长度；空列表返回空 `Vec` 且不 panic
- **AND** 对每个输入位置 `i`，`result[i]` 与 `source.read_physical(lines[i])` 的 `Some`/`None` 及字符串内容逐字节完全相等；越界位置均为 `None`；重复索引每处均返回相同内容；乱序/降序输入结果保持输入顺序而非排序后顺序
- **AND** 读取结果不受输入中越界/重复项影响，合法项内容与单独读取完全一致

#### Scenario: 多编码与行切分边界逐字节一致

- **WHEN** 对 UTF-8、GBK、UTF-16 LE、UTF-16 BE 内容（含无 BOM 与带 BOM、CRLF 与 LF、空行、仅空白行、末尾无换行、末尾连续换行、行内 LF、空文件、仅 BOM 文件、超过 1MiB 且命中/跨检查点的超长行）分别以升序、乱序、乱序+重复+越界混合列表调用批量接口与逐行 `read_physical`
- **THEN** 每个请求位置两端结果逐项完全相同（`Some` 文本逐字节相等或同为 `None`）；UTF-16 LE/BE 换行按双字节码元对齐切分，不产生伪换行/漏行；CRLF 行尾 CR 按既有 `line_break` 规则与 `decode_line` 去除；空文件/仅 BOM 文件 `line_count == 0`，所有位置返回 `None`；末尾无换行最后一行内容与逐行完全一致；超长行完整解码且不被批量接口截断/丢弃
- **AND** 批量接口的行推进与 `RawLineIter::from_line`/`find_break` 对 UTF-16 双字节换行、CRLF、末尾无换行的切分结果与逐行 `read_physical`（`locate` + `line_slice`）逐字节一致

#### Scenario: 跨多检查点、跨块与大间隙仍正确且不发生线性长扫

- **WHEN** 请求行集合同处一个 1MiB 检查点块（同块密集间隔与同块稀疏间隔）、恰好跨检查点边界、跨多个检查点块、包含极大行号间隙（如相隔千万行）以及连续 730 行
- **THEN** 批量接口输出与逐行 `read_physical` 逐项完全一致，包含目标行恰好为检查点行、检查点后一行、最后一行、`line_count` 与越界行
- **AND** 同块内请求不重复从块起点扫描前缀；跨检查点/大间隙请求从目标所属最近检查点重新定位而非线性扫过中间全部行（不出现大间隙 70ms 级线性扫描退化）；`RawLineIter::from_line` 在 `from_line == line_count`、空源、仅 BOM 源与超界时返回 `None` 的既有语义保持不变
- **AND** 游标跳转判定基于 `LineIndex::checkpoints` 的块区间（目标行所属检查点块与当前块相同则顺序推进，不同则 `RawLineIter::from_line` 重新定位），无任意行差阈值；块结束行按下一检查点行号或 `line_count` 定义；目标恰为检查点行/首行/末行/越界均有明确定义且无 off-by-one

#### Scenario: 检查点跳转与去重不重复 locate（确定性测试探针）

- **WHEN** 使用仅 `#[cfg(test)]` 的私有计数探针（记录 `from_line`/`locate` 跳转次数、顺序 `next()` 推进次数、`decode_line` 次数；生产构建无计数分支）分别运行：同块升序间隔 6 ×150、跨 K 个检查点块的目标集合、重复 100 次同一行、单行、乱序/降序 150 目标
- **THEN** 同块升序 150 目标 `jumps == 1`、`decodes == 150`、顺序推进覆盖首尾行跨度；跨 K 个不同检查点块 `jumps == K`（每块最多一次 `from_line`，不重复 locate 已前进前缀）；重复 100 次同一行 `jumps == 1` 且 `decodes == 1`（其余位克隆）；单行 `jumps == 1` 且 `decodes == 1`
- **AND** 乱序/降序 150 目标排序去重后与升序具有相同跳转/解码统计且输出按原输入顺序回填；`from_line` 起始位置对应目标行且其首次 `.next()` 返回行号 `== target`、后续推进无 off-by-one；不写耗时断言

### Requirement: 全部读取/渲染/导出热路径接入批量接口且输出逐字段/逐字节等价

受影响热路径 MUST 使用新的批量物理行读取（无过滤连续窗口可继续使用既有顺序游标 `read_physical_window`，但不得回退），MUST 保持全部既有输出、顺序、截断、变换、渲染计划复用与错误/缺失语义完全不变：
`display_view::Session::read_display_rows`、`state::Session::read_visible_lines`（过滤分支）、`state::Session::read_lines_by_indices`、`state::Session::search_results_page`、`export_view::ExportSnapshot::rows_window`（过滤分支）、`core::render::render_visible_rows`。

#### Scenario: `read_display_rows` 无过滤、过滤、折叠占位、展开隐藏段与隐藏间隙合并输出逐字段一致

- **WHEN** 对同一会话分别构造无过滤视图、过滤/稀疏视图（含相邻可见行间 1、2、4 行隐藏间隙与 >4 行大间隙）、折叠占位行（前导折叠段）、已展开隐藏段、Placeholder 与 Line 交错的窗口、带 fold 控制元数据的真实行窗口，调用 `read_display_rows(start_row, count)`（含 count=0、越界起点、窗口跨占位/真实行边界）
- **THEN** 返回 `Vec<Option<DisplayRow>>` 长度与每项 `Some`/`None` 与旧实现完全一致；每个 `DisplayRow::FoldPlaceholder { run_start, run_len }` 逐字段相等；每个 `DisplayRow::Line` 的 `index`、`content`（逐字节）、`segments` 长度/顺序/每段 `start`/`end`/`style_token`、`row_style` 的 `background_token`/`color_token` 存在性与值、`visual_index`、`hidden`、`fold`（`run_start`/`run_len`/`expanded`）逐字段完全相等
- **AND** 接入批量游标后一次收集窗口内全部 `Line` 物理行批量读取并按 `core_rows` 顺序消费（仅 `Line` 消耗批量槽位，`Placeholder` 不消耗槽位，绝不串位）；明确移除第 6 轮 `MAX_HIDDEN_GAP = 4` 常量与合并分支，隐藏间隙行不进入批量请求、不被解码/渲染/输出，且不得改变任何可见/展开行输出或占位/fold 顺序（第 6 轮既有测试继续通过）
- **AND** 变换（`REPLACE`/`TRANSFORM`）与渲染图层（HIGHLIGHT/LEVEL/JSON 等）结果与旧实现一致，`TransformPlan`/`RenderPlan` 仍在同一视图内复用且不逐行重编译

#### Scenario: `read_visible_lines` 过滤/无过滤与 `read_lines_by_indices` 预览输出及上限一致

- **WHEN** 调用 `read_visible_lines(start_line, count)`（无过滤分支与过滤分支，含 count=0、起点越界、过滤后可见行跨越多个检查点/隐藏段）及 `read_lines_by_indices(indices)`（含 0/1/100/101 条、乱序、重复索引、越界索引混合、连续与间隔 6 行索引）
- **THEN** `read_visible_lines` 返回 `Vec<Value>` 的长度/顺序/每项缺失 `Value::Null` 或行对象的 `index`/`content`/`segments`/`rowStyle` 逐字段与旧实现一致（过滤分支内容经 `RENDER_LINE_MAX_BYTES=10000` 截断+标记并应用当前变换计划）
- **AND** `read_lines_by_indices` 仍只处理前 100 条（第 101 条起忽略且不读取），按输入顺序返回，乱序索引保持乱序输出，重复索引各自输出一行相同文本，越界索引跳过不输出；每行对象仍为 `{"index": idx, "text": text}`，`text` 经 `PREVIEW_LINE_MAX_BYTES=200` 截断、不追加截断标记、仍应用当前变换计划，与旧实现逐字节一致

#### Scenario: `search_results_page` 上限、顺序、缺失与隐藏标记语义一致

- **WHEN** 调用 `search_results_page(start_rank, count)`，覆盖负起点/非正 count、起点超匹配数、count=100/200/730、匹配位图稀疏/密集/跨检查点、无过滤与过滤视图（匹配物理行可能包含隐藏行）、变换层存在与缺失
- **THEN** `start_rank < 0 || count <= 0` 返回空；`limit = min(count, 200)`（730 截断为 200 行）；按 rank 升序输出且 `select(rank)` 为 `None` 的 rank 跳过不输出，每个输出行仍为 `{"rank", "visualIndex", "content", "hidden"}` 且字段值/顺序与旧实现完全一致
- **AND** 物理行不在可见集时 `visualIndex = -1`、`hidden = true`；在可见集时 `visualIndex` 为其可见 rank 且 `hidden = false`；内容经 `RENDER_LINE_MAX_BYTES=10000` 清洗/截断/变换后与旧实现逐字节一致，源行缺失时内容保持旧行为空字符串，不 panic、不改变输出条数

#### Scenario: `ExportSnapshot::rows_window` 与 `render_visible_rows` 输出、跳过与计划复用一致

- **WHEN** 对过滤与无过滤 `ExportSnapshot` 调用 `rows_window(visual_start, count)`（含 count=0、越界起点、跨多块过滤行、会话后续 `CommitPlan`/`SetDecorations` 图层变更后），以及调用核心 `render_visible_rows(source, plan, start_visual, count, transform_layers, layers, json_lines)`（无过滤与过滤位图、count=0、起点越界、含无效行/变换/多渲染层）
- **THEN** `rows_window` 过滤分支跳过 `None` 与越界行，仍按原顺序返回与旧实现完全相同的 `(physical, content)` 序列；内容经 `RENDER_LINE_MAX_BYTES` 清洗/截断/追加标记并应用快照自身 `transform_plan`；无过滤分支仍返回 `(visual_start + offset, content)` 并跳过 `None`；快照输出不受会话后续图层/计划变更影响
- **AND** `render_visible_rows` 保持签名与返回 `Vec<RenderedRow>`，无过滤/过滤均按原顺序跳过 `None` 行，每行 `line`/`segments`/`row_style` 与旧实现逐字段一致；每个窗口仍只编译一次 `TransformPlan` 与 `RenderPlan`，不逐行重编译，不改变 `clean_and_truncate_line` 的 CR 清除、行内 LF 转空格、10000 字节 UTF-8 边界截断与截断标记语义

#### Scenario: 第 6 轮预编译计划与私有状态完整保留复用

- **WHEN** 运行本轮改动后的全部读取/渲染/导出/刷新路径与第 6 轮相关单测
- **THEN** `Session` 的私有渲染输入字段与访问器（`layers`/`layers_json`/`render_layers`/`json_info`/`render_plan`/`transform_plan`）、受控更新入口（`install_layers`/`set_json_info`/`refresh_render_plans`）及 `ExportSnapshot.transform_plan` 均保留且继续被所有热路径复用；不出现逐行 `render_line_content`/`transform_content`/`format_view_line` 重编译，不新写绕过受控入口的字段赋值
- **AND** 现有计划复用确定性测试（`Arc::ptr_eq`/`#[cfg(test)]` 编译计数/刷新重建）全部继续通过，渲染/变换计划构建次数不因本轮批量读取增加或改变

### Requirement: 计划/源版本变化后读取正确且无跨请求缓存

批量读取与全部接入路径 MUST 在视图计划、源版本、编码或监视刷新后读取最新语义，MUST NOT 引入全局/线程局部/跨请求缓存、跨行缓存或旧源游标复用；`ExportSnapshot` 与并发多会话 MUST 隔离。

#### Scenario: 计划/源版本/编码/watch 刷新后输出正确

- **WHEN** 同一会话依次执行打开、`CommitPlan`（图层增删/禁用/重排/配置/仅颜色变化/搜索过滤变化）、`SetDecorations`、`CommitEncoding`（切换 UTF-8/GBK/UTF-16 LE/BE 改变行内容与索引）、`CheckFileWatch` 刷新（append、rewrite、truncate）后调用 `read_display_rows`、`read_visible_lines`、`read_lines_by_indices`、`search_results_page`、`render_visible_rows` 及导出 `rows_window`
- **THEN** 每次读取/导出结果与使用最新 `SourceFile` 索引/编码与最新 `RenderPlan`/`TransformPlan` 即时计算的结果逐字段一致，不出现旧编码/旧行边界/旧过滤或旧样式/变换
- **AND** 批量接口每次调用均基于当前 `&SourceFile` 的索引与数据即时遍历，不保留上次 locate/行文本/排序状态跨调用复用；不存在新增全局、静态、线程局部或会话内跨请求行缓存
- **AND** 导出快照持有自身源快照与 `TransformPlan`，创建后会话图层/源变化不影响快照输出；多个不同配置会话并发/交替读取互不串扰，无数据竞争/panic/死锁

#### Scenario: 内存有界与只读并发安全

- **WHEN** 以大量不同窗口/行集合（升序、降序、乱序、重复、大间隙）并发调用批量接口，并多次读取/导出/切换视图
- **THEN** 单次批量读取只分配与输入行数 O(k) 成正比的结果/索引临时空间与唯一目标行解码字符串（重复项 clone），不复制整文件/整块不必要数据，不按文件总行数分配，不按历史请求累积状态；隐藏间隙行不被解码
- **AND** 各调用方上限与内存：`read_lines_by_indices` k ≤ 100、`search_results_page` k ≤ 200、`read_display_rows`/`read_visible_lines` 宿主窗口上限 2000（任意 k O(k)）、导出默认窗口 1024（任意 k O(k)）、`render_visible_rows` 任意 `count` 仅 O(k) 输出与临时量
- **AND** 接口仅需 `&self`，内部仅使用栈上局部游标/本调用临时集合，无新增内部可变性、锁、unsafe 或全局状态；同一 `SourceFile` 可被多线程只读并发调用且结果与串行逐项一致；读取为同步有界工作，不改变取消令牌/watch 任务/源版本刷新语义

### Requirement: 性能目标与回归护栏（真实基准验收，不写脆弱耗时单测）

在保持上述逐项/逐字段等价的前提下，批量读取与热路径接入 MUST 使同块稀疏读取、宿主搜索页/过滤显示行/过滤可见行/预览/同块导出窗口/核心渲染窗口相对 Phase 1 基线显著下降，且连续/无过滤/宽间隔/大间隙/跨块稀疏路径不得回退。验收 MUST 使用真实 fixture 与临时基准记录环境、命令、每轮原始值与中位数（不写绝对耗时单测硬断言），并与同机同轮旧实现/旧二进制对比。

#### Scenario: 核心与宿主性能达到 ≥10× 目标且不回退

- **WHEN** 在固定机器与真实 1.3GB 日志（22,919,353 行）/同块导出 fixture 上，以 release 构建、预热后多轮取中位数，比较未修改旧实现（Phase 1 基线或同轮旧二进制/源码副本）与新实现
- **THEN** 核心同块间隔 6 行 ×150 `raw_line` 从基线 15.368ms（另一轮 14.001ms）降至 ≤1.54ms（≥10×，期望接近顺序游标 ~0.11ms）；@5,000,000 从 10.250ms 降至 ≤1.03ms；同块间隔 200 ×50 从 2.618ms 降至 ≤0.26ms；跨检查点间隔 6 ×150 从 1.576ms 降至 ≤0.16ms；连续 730 行从 70.300ms 降至 ≤7.03ms；单行 @1M/@3M（0.0881/0.0922ms）不回退（≤10% 噪声）；重复 100 次同一行从 9.043ms 降至 ≤0.90ms（去重 1 次 locate+解码）；乱序/降序间隔 6 ×150 从 13.944/13.836ms 降至 ≤1.39ms
- **AND** 宿主 `get_search_results_page` 200 @rank 500,000 从 23.082ms 降至 ≤2.31ms（≥10×），100 @rank 500,000 从 11.583ms 降至 ≤1.16ms，200 @rank 2,000,000 读定位本身 ≥10×（受 RPC 固定往返/序列化下界约 0.6–0.8ms 限制，绝对口径修订为 ≤0.90ms，Phase 4 实测 0.698ms / 7.9× 并记录 `ping` 0.363ms、count=0 0.389ms 证据）；`read_display_rows` 过滤 100/730 @visible 500,000 从 11.251/45.362ms 降至 ≤1.13/4.54ms；`read_visible_lines` 过滤 100 @visible 500,000 从 11.383ms 降至 ≤1.14ms；`get_lines_by_indices` 连续/间隔 6 的 100 行从 10.574/10.600ms 降至 ≤1.06ms、乱序 100 行从 9.962ms 降至 ≤0.996ms；`export_visible_content` 同块过滤 150 行在隔离行读取的小行 fixture（17k 空行 + 150 ERROR，18KB，避免 ~5ms 快照文件指纹固定成本）从 13.342ms 降至 ≤1.33ms（Phase 4 实测 0.657ms / 20.3×），原 1.1MB fixture 同轮 16.442→5.826ms（2.82×，固定指纹成本为主）如实并列记录；核心 `render_visible_rows` 无过滤/过滤 100 与过滤 730 从 9.895/9.767/37.358ms 降至 ≤0.99/0.98/3.74ms
- **AND** 无过滤连续窗口/宽间隔/大间隙/近检查点/跨块稀疏不回退（中位数回退不超过 10% 测量噪声）：宿主 `read_display_rows` 无过滤 100（0.619ms）、`read_visible_lines` 无过滤 100（0.662ms）、`get_lines_by_indices` 宽间隔 50（2.806ms）、`get_search_results_page` 200 @rank 1,000,000（1.894ms）、导出 rare 42 行跨块（5.913ms；Phase 4 同轮 5.846→6.131ms，+4.9% 噪声内）、核心大间隙 2 行（0.120ms）与宽间隔 150 行（8.932ms；Phase 4 同轮 8.411→5.897ms，1.43×；跨度约 53 块每块 2–3 目标）均不得退化；跨不同检查点块的稀疏导出每行仍需一次块内 locate，允许持平但不得回退
- **AND** 批量接口确定性测试的跳转/解码计数断言与调用方逐字段对拍不依赖运行时间；性能验收目标表同时记录在 `tasks.md` 与 `design.md`，Phase 4 记录每轮原始值/中位数/环境/命令到 `docs/BENCHMARKS.md` 最小 append
- **AND** 使用临时基准/fixture（`/tmp/opencode`，结束清理）记录环境、命令、每轮原始值/中位数到 `docs/BENCHMARKS.md`；常规测试不包含易抖动的绝对耗时断言、sleep 或 wall-clock 阈值

#### Scenario: 正确性与复用由确定性测试保障

- **WHEN** 运行 `cargo test --workspace` 中的新增核心/宿主单测（不依赖耗时阈值）
- **THEN** 存在覆盖批量接口全场景（升序/降序/乱序/重复/越界/空/多编码/CRLF/仅 BOM/无末尾换行/超长行/跨检查点/大间隙）与逐行 `read_physical` 逐项断言相等的测试
- **AND** 存在覆盖 6 个热路径与旧参考/即时计算逐字段对拍的测试，包括 `read_display_rows` 过滤/折叠占位/展开/隐藏间隙（含第 6 轮 ≤4 间隙合并测试保留）、`read_visible_lines` 过滤/无过滤、`read_lines_by_indices` 乱序/重复/越界/100 截断、`search_results_page` 上限 200/缺失/隐藏、`rows_window` 过滤/快照计划、`render_visible_rows` 无过滤/过滤与计划每窗口编译一次
- **AND** 存在计划/编码/watch 刷新后正确性与快照/多会话隔离的确定性测试；测试断言输出内容/结构/计划身份，不依赖运行时间或 sleep

### Requirement: 不改变协议、前端、字段、依赖与版本

本轮优化 MUST 仅改变核心批量读取与相关调用点实现，MUST NOT 修改 RPC 协议命令/事件/错误码、协议生成类型、前端代码、DTO 字段与序列化格式、外部依赖或版本号；不得改动无关既有文件/未提交改动。

#### Scenario: 协议/前端/依赖/字段/版本零变化

- **WHEN** 运行工作区类型检查、Rust 测试与协议校验（`npm run protocol:check` 等效）并对比变更文件清单
- **THEN** `loglayer-protocol`、生成类型、前端、`Cargo.toml`/`Cargo.lock`/`package.json`/版本文件均无变化；`cargo check --workspace`、`cargo test --workspace` 与协议校验通过
- **AND** 未修改 `crates/loglayer-local/src/access.rs`、`rpc.rs` 或其它既有 OpenSpec；仅对 `source.rs`/`render.rs`/`display_view.rs`/`state.rs`/`export_view.rs` 及相关测试与 `docs/BENCHMARKS.md` 做最小局部 diff，不覆盖/格式化既有第 1–6 轮未提交改动，不 commit、不升版本、不发布、不 archive

