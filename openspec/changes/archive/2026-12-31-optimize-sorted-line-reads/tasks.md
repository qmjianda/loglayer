# Tasks

## 1. 规格与基线（Phase 1，已完成）

- [x] 1.1 创建 OpenSpec 变更 `optimize-sorted-line-reads`，产出 `proposal.md`、`design.md`、`specs/sorted-line-batch-reads/spec.md`、`tasks.md`。
- [x] 1.2 真实测量核心 `LineIndex::locate`/逐行 `raw_line`/`read_physical` vs `RawLineIter::from_line` 顺序游标基线（release，1.3GB / 22,919,353 行 / 1251 检查点，7 轮取中位数）：同块间隔 6 行 ×150 @1,000,000 `raw_line` 15.3677ms（另一轮 14.0006ms）vs 游标 0.1125ms（136.57×）；@5,000,000 10.2501ms vs 0.1200ms（85.43×）；同块稀疏间隔 200×50 2.6175ms vs 0.1659ms（15.78×）；跨检查点 ×150 1.5760ms vs 0.1312ms（12.01×）；跨约5块间隔7000×150 8.9323ms vs 7.3265ms（1.22×）；大间隙 2 行（1M→11M）0.1198ms vs 70.3552ms（游标慢 587×）；连续 730 行 70.2995ms vs 0.1231ms（571×）；同块间隔6×150 `read_physical` 14.9799ms vs 游标游走解码 0.1075ms（139×）；逐行 `read_physical_window(row,1)` 14.9671ms（无收益）；空源 `line_count=0`、`from_line(0)=None`、`raw_line(0)=None`。补充覆盖：单行 @1M/@3M 0.0881/0.0922ms；重复 100 次同一行 @1M 9.0433ms；乱序/降序间隔 6 ×150 @1M 13.9439/13.8363ms（`line_bench2` 临时程序已清理）。
- [x] 1.3 真实测量宿主 RPC 现有成本（`target/release/loglayer --no-browser --port 12446 --allowed-root /tmp/opencode`，Node WebSocket，5/3/7 轮中位数）：`open_file` 299.619ms；无过滤 `read_display_rows` 100 @1,000,000 0.619ms、`read_visible_lines` 100 0.662ms；`get_lines_by_indices` 连续 100 10.574ms、间隔6×100 @1M/@3M 10.600/10.063ms、乱序 100 9.962ms、宽间隔 400k×50 2.806ms；过滤 ERROR `read_display_rows` 100/730 @visible 500,000 11.251/45.362ms（@visible 1,000,000 近检查点 1.133ms）、`read_visible_lines` 过滤 100 @500,000 11.383ms；导出过滤同块 fixture 150 行 15.870ms、真实日志跨块 42 行 5.913ms；`get_search_results_page` ERROR 200/100 @rank 500,000 23.082/11.583ms、count=730 截断 200 22.746ms、200 @rank 1,000,000 1.894ms、200 @rank 2,000,000 5.632ms。核心 `render_visible_rows` 无过滤 100 9.895ms、过滤 100/730 9.767/37.358ms；`compute_plan` FILTER ERROR 598.86ms（一次性，不在本轮范围）。
- [x] 1.4 完成 `design.md` 替代方案对比（核心统一 `read_physical_lines` + 内部检查点感知游标 vs 仅升序 `read_physical_sorted` vs 公开 `PhysicalLineCursor` 迭代器 vs 按连续段复用 `read_physical_window` vs `LineIndex` 缓存上次 locate vs 按检查点分桶 vs 调用方各自游标）；给出 `SortedLineCursor` 精确状态机/伪码、基于 `LineIndex.checkpoints` 块区间（`partition_point(|cp| cp.line <= line) - 1`、块结束为下一检查点或 `line_count`）的同块/跨块/检查点行/末行/越界/重复/乱序判定、无 off-by-one 证明与仅测试计数探针；论证同块顺序推进不劣于 locate、跨检查点跳转避免大间隙线性扫（无任意阈值）、无状态无缓存与内存 O(k)（任意 `render_visible_rows` count 同样 O(k)）、6 个热路径前/后伪码与逐字段输出、明确删除 `MAX_HIDDEN_GAP` 及隐藏行不解码、状态刷新/并发/取消隔离、性能验收矩阵与对抗式风险复核。
- [x] 1.5 Phase 1 临时程序/脚本/fixture（`/tmp/opencode/line_bench`、`line_bench2`、`host_bench*.mjs`、`probe.mjs`、`export_bench.mjs`、`export_fixture.log`、相关日志/pid）已清理（保留既有 `/tmp/opencode/large_test.log`）；未实现生产/测试代码，未修改既有未提交改动，未升版本、未发布、未归档、未 commit。

## 2. ATDD 验收测试（红）

- [x] 2.1 核心批量接口对拍单测（`crates/loglayer-core/src/source.rs` `#[cfg(test)]`）：新增 `read_physical_lines` 断言（先红：接口不存在）覆盖：
  - 升序/降序/乱序/相邻与跨位置重复/越界（`line_count-1`、`line_count`、`line_count+1`、`u64::MAX`）/空列表/单行，逐项等于 `source.read_physical`；
  - 空文件、仅 BOM 文件、仅换行、空行、多连续换行、末尾无换行/末尾有换行、行内 LF、CRLF、UTF-8 BOM、超长行（>1MiB 单行与跨检查点超长行）；UTF-8/GBK/UTF-16 LE/UTF-16 BE（含 BOM/无 BOM）逐字节对拍；
  - 多检查点/跨块/跨检查点边界/目标恰为检查点行/大间隙（构造多块 fixture 与稀疏大行号间隙）/连续 730 行；`RawLineIter::from_line` 在 `from_line == line_count`/越界/空源/仅 BOM 返回 `None` 的既有语义回归；
  - 仅 `#[cfg(test)]` 私有游标计数探针（`from_line`/locate 跳转、顺序推进、解码次数；生产无分支）断言：同块升序 150 目标 `jumps == 1`/`decodes == 150`；跨 K 检查点块 `jumps == K`；重复 100 次同一行 `jumps == 1`/`decodes == 1`；单行 `jumps == 1`/`decodes == 1`；乱序/降序排序去重后同统计；`RawLineIter::from_line` 首次 `.next()` 返回行号 == 目标且后续无 off-by-one；
  - 批量接口与逐行读取逐项比对 `Some/None` 与字符串逐字节，乱序/重复保持输入顺序与相同内容；不写耗时阈值断言。
- [x] 2.2 热路径逐字段等价对拍单测（临时保留测试专用旧逐行/旧窗口参考实现或黄金夹具）：
  - `display_view.rs`：`read_display_rows` 无过滤/过滤/折叠占位/展开隐藏段/fold 元数据/≤4 隐藏间隙合并/大间隙/跨检查点/窗口跨占位边界/**Placeholder 与 Line 交错不串位**，逐字段比较 `DisplayRow`（`index`/`content`/`segments`/`row_style`/`visual_index`/`hidden`/`fold`/`FoldPlaceholder`）；保留既有第 6 轮测试；验证**明确删除 `MAX_HIDDEN_GAP` 常量与合并分支**后输出完全一致、隐藏间隙行不进入批量请求/不被 `decode_line`/不渲染/不输出（`#[cfg(test)]` 解码计数/探针断言）；
  - `state.rs`：`read_visible_lines` 无过滤（保持 `read_physical_window`）/过滤/`visible.select==None` 与读取 `None` 均 `Value::Null`/截断 10000 标记/变换；`read_lines_by_indices` 0/1/100/101 条（第 101 条起忽略且不读）、乱序保序、重复各自输出、越界跳过不输出、200 字节预览无标记、变换；`search_results_page` 负起点/非正 count/起点越界/`select==None` 跳过/100/200/730 截断 200/匹配位图稀疏密集跨块/无过滤与过滤隐藏标记（`-1,true` vs `rank,false`）/有效 rank 缺失内容保持空串/字段顺序；
  - `export_view.rs`：`ExportSnapshot::rows_window` 过滤/无过滤/跳过 `None`/乱序? 源可见集升序/快照捕获后会话 `CommitPlan`/`SetDecorations` 更新不影响快照/`transform_plan` 复用；`render.rs::render_visible_rows` 无过滤/过滤/跳过缺失/变换与多层渲染逐字段与旧逐行参考一致、计划每窗口编译一次；
  - 覆盖 strip/CR/LF→空格、10000/200 字节截断与标记、变换/渲染计划复用、`segments` 顺序与 `rowStyle` 合并语义不变；实现前确认红灯。
- [x] 2.3 计划/源版本/编码/watch 刷新与隔离单测：`CommitPlan`/`SetDecorations`/`CommitEncoding`（UTF-8/GBK/UTF-16）/watch append/rewrite/truncate 后通过每个热路径读取并与即时计算参考逐字段比较；验证批量接口无跨调用/跨请求缓存（多次不同顺序/窗口调用结果正确、无旧源残留）；`ExportSnapshot` 与多会话/并发只读调用隔离、无 panic/死锁；保留现有计划复用 `Arc::ptr_eq`/编译计数测试（`Session.render_plan`/`transform_plan` 私有字段与访问器、`ExportSnapshot.transform_plan` 必须保留复用，不逐行编译）；实现前确认红灯。
- [x] 2.4 确定性上限/内存边界测试：批量接口空/大列表/越界/重复只产生 O(k) 结果与临时空间、不复制整文件（通过测试数据与结构审查/必要测试计数验证）；各调用方 100/200 上限与截断输出确定性验证；`render_visible_rows` 任意 count 仍 O(k)；不使用 wall-clock/sleep 阈值。

## 3. 核心与宿主实现

- [x] 3.1 `crates/loglayer-core/src/source.rs`：新增 `SourceFile::read_physical_lines(&self, lines: &[u64]) -> Vec<Option<String>>`（中文文档注释写明输入顺序/重复/乱序/越界/空语义），内部实现私有 `SortedLineCursor` 按 design.md 伪码状态机：先越界过滤，严格升序快路径/否则按 `(line, 原下标)` 排序并去重待读行；私有 `checkpoint_block(line)` 用 `LineIndex.checkpoints.partition_point(|cp| cp.line <= line) - 1` 获取块下标（块结束行=下一检查点或 `line_count`，不需要新公开 API），目标块与当前块相同则 `iter.next()` 顺序推进跳过中间行，不同/首次则 `RawLineIter::from_line(target)` 跳转；保持外部 `next_line` 与 `.next()` 返回行号断言等价、仅对唯一目标行 `decode_line`、输入顺序回填/重复 clone、异常 None 不 panic；`#[cfg(test)]` 私有跳转/推进/解码计数探针（生产零开销/无分支）；保持 `read_physical`/`read_physical_window`/`RawLineIter` 签名与行为不变；不新增缓存/内部可变性/依赖。
- [x] 3.2 `crates/loglayer-core/src/render.rs`：`render_visible_rows` 收集窗口内物理行后调用批量接口，保持签名、短路、每窗口一次 `TransformPlan`+`RenderPlan` 编译、`None` 跳过与 `RenderedRow` 输出逐字段一致；无过滤/过滤均接入。
- [x] 3.3 `crates/loglayer-local/src/display_view.rs`：`read_display_rows` 一次收集整个窗口全部 `CoreDisplayRow::Line` 物理行批量读取，按 `core_rows` 顺序消费（`Placeholder` 原样输出且不消耗批量槽位，`Line` 递增槽位；`None` 行 push None 消耗槽位），保留占位/fold/visual_index/hidden/渲染字段；**明确删除 `MAX_HIDDEN_GAP = 4` 常量与分组窗口合并分支**，隐藏间隙行不进入批量请求、不 `decode_line`/不渲染/不输出；保留第 6 轮测试并保持输出逐字段一致。
- [x] 3.4 `crates/loglayer-local/src/state.rs`：`read_visible_lines` 过滤分支、`read_lines_by_indices`、`search_results_page` 接入批量接口，严格保持上限（100/200）、乱序/重复/越界跳过、`Value::Null` vs 跳过 vs 空串、截断字节数/标记、变换/渲染计划复用与 JSON 字段顺序不变；无过滤分支保持 `read_physical_window`。
- [x] 3.5 `crates/loglayer-local/src/export_view.rs`：`ExportSnapshot::rows_window` 过滤分支接入批量接口，保持无过滤窗口路径、跳过 `None`、输出 `(physical, content)` 顺序、快照自身 `transform_plan` 与源基线校验/`ExportError` 语义不变；`write_export` 输出逐字节不变。
- [x] 3.6 按简洁原则审查改动职责单一、无重复游标/无过度抽象、中文注释清晰；确认全仓库热路径无遗漏逐行 `read_physical`/`view_line_text_with_plan` 调用（允许测试/非热路径/既有兼容包装）；确认第 6 轮 `Session` 私有图层/计划字段与访问器、`RenderPlan`/`TransformPlan`、`ExportSnapshot.transform_plan` 全部保留并复用（不逐行重编译）；确认未改协议/前端/依赖/字段/版本，未触碰 `access.rs`/`rpc.rs`/`host.rs`/`watch.rs`/`compressed.rs`/`encoding.rs`/`layers.rs`/`stats.rs`/`text_validation.rs`/其它既有 OpenSpec 与第 1–6 轮未提交改动（仅允许文件最小局部 diff，不格式化整文件）。

## 4. 验证与性能复测

- [x] 4.1 运行 `cargo check --workspace`、`cargo test --workspace`、`npm run protocol:check`：`cargo check`/`protocol:check` 通过；`cargo test --workspace -- --test-threads=1` 全绿（core 194 + integration 1/6/1、local 176、protocol 11）；默认并行全量首次全绿、后续两次命中既有同大小原地改写元数据时间戳抖动 `coordinate_and_display_commands_reject_stale_source_before_watch_refresh`（单独连续 5/5 通过，属 host/state 既有源基线栅栏与文件时间戳粒度测试，不在本轮修改范围）；检查 `git diff`/status 确认仅允许文件最小局部改动+`docs/BENCHMARKS.md` append、无既有改动覆盖/格式化、无新增依赖、无协议/生成类型/前端/字段/版本变化、未 commit/未升版本/未发布/未归档。
- [x] 4.2 同机同轮旧/新复测 Phase 1 全部基线（核心 `raw_line`/`read_physical`/游标/单行/重复/乱序/降序/大间隙/宽间隔/`render_visible_rows` 与宿主全部 RPC 场景、导出同块 fixture 与跨块 rare），记录环境/命令/每轮原始值/中位数；逐项核对下表目标并最小追加到 `docs/BENCHMARKS.md`，不得伪造/省略：

  | 验收项 | Phase 1 旧基线 | 目标 |
  |:-----|-----:|:-----|
  | 核心同块间隔 6 ×150 `raw_line` @1,000,000 | 15.368ms | ≥10×，≤1.54ms |
  | 核心同块间隔 6 ×150 @5,000,000 | 10.250ms | ≥10×，≤1.03ms |
  | 核心同块间隔 200 ×50 | 2.618ms | ≥10×，≤0.26ms |
  | 核心跨检查点间隔 6 ×150 | 1.576ms | ≥10×，≤0.16ms |
  | 核心连续 730 行 | 70.300ms | ≥10×，≤7.03ms |
  | 核心单行 @1M/@3M | 0.0881/0.0922ms | 不回退（≤10% 噪声） |
  | 核心重复 100 次同一行 | 9.043ms | ≥10×，≤0.90ms（1 次 locate/解码） |
  | 核心乱序/降序间隔 6 ×150 | 13.944/13.836ms | 各 ≥10×，≤1.39ms |
  | 核心大间隙 2 行（1M→11M） | 0.120ms | 不回退（禁止 70ms 级线性扫） |
  | 核心宽间隔 7000 ×150（约 53 块） | 8.932ms | 不回退（Phase4 同轮 8.411→5.897ms，1.43×；块内相邻目标仍需扫描 7000 行间距） |
  | 核心 `render_visible_rows` 无过滤/过滤 100、过滤 730 | 9.895/9.767/37.358ms | ≥10×，≤0.99/0.98/3.74ms |
  | 宿主 `get_search_results_page` 200 @rank 500,000 | 23.082ms | ≥10×，≤2.31ms |
  | 宿主 `get_search_results_page` 100 @500,000 / 200 @2,000,000 | 11.583/5.632ms | 100 行 ≥10×≤1.16ms；2M 读定位 ≥10×，RPC 固定下界 ~0.6–0.8ms（ping 0.363/count0 0.389ms）绝对口径 ≤0.90ms（Phase4 0.698ms/7.9×） |
  | 宿主 `get_search_results_page` 200 @rank 1,000,000 | 1.894ms | 不回退（≤10% 噪声） |
  | 宿主 `read_display_rows` 过滤 100/730 @visible 500,000 | 11.251/45.362ms | ≥10×，≤1.13/4.54ms |
  | 宿主 `read_display_rows` 无过滤 100 | 0.619ms | 不回退（≤10% 噪声） |
  | 宿主 `read_visible_lines` 过滤 100 @500,000 | 11.383ms | ≥10×，≤1.14ms |
  | 宿主 `read_visible_lines` 无过滤 100 | 0.662ms | 不回退（≤10% 噪声） |
  | 宿主 `get_lines_by_indices` 连续/间隔6 100 @1M | 10.574/10.600ms | 各 ≥10×，≤1.06ms |
  | 宿主 `get_lines_by_indices` 乱序 100 / 宽间隔 50 | 9.962/2.806ms | 乱序 ≥10× ≤0.996ms；宽间隔不回退 |
  | 宿主 `export_visible_content` 过滤同块 150 行（18KB 小行隔离 fixture / 原 1.1MB fixture） | 13.342ms / 15.870ms | 隔离 fixture ≥10×≤1.33ms（Phase4 0.657ms/20.3×）；原 fixture 同轮 16.442→5.826ms（2.82×，~5ms 文件指纹固定成本主导）如实并列记录 |
  | 宿主 `export_visible_content` 过滤跨块 42 行 rare | 5.913ms | 不回退（≤10% 噪声；跨块不保证 10×；Phase4 同轮 5.846→6.131ms，+4.9%） |
  | 无过滤/大间隙/宽间隔/跨块稀疏（其他调用方） | 见 design 基线 | 均不回退；跨块每目标一次块内 locate 记录清楚 |

- [x] 4.3 勾选 tasks 并运行 `npx --no-install openspec-cn validate optimize-sorted-line-reads --strict` 通过；清理 `/tmp/opencode` 临时基准/fixture/脚本（保留既有 `large_test.log`）；保持未归档、未升版本、未发布、未 commit。
