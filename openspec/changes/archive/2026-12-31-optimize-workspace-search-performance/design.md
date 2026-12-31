## Context

现状（`crates/loglayer-local/src/host.rs` 的 `search_workspace_impl`，约 3107 行）：

- 通过 `walk_workspace_files` 递归收集最多 `WORKSPACE_SEARCH_MAX_FILES = 2000` 个可搜索文件；`query.is_empty()` 直接返回空结果；`max_results` 封顶 `WORKSPACE_SEARCH_MAX_RESULTS = 5000`；正则在枚举文件前编译，非法表达式返回 `InvalidInput`（“搜索表达式无效”）。
- 在一个 `tokio::task::spawn_blocking` 中串行遍历文件：`.gz` 先调用 `loglayer_core::compressed::materialize_gzip`（受管缓存解压），再 `SourceFile::open(&open_path, &path, compressed, None, generation)`，然后 `for (idx, bytes) in source.raw_lines()` 逐行匹配；命中且未超上限时调用 `source.decode_line(bytes)` + `render::clean_and_truncate_line(..., VIEW_LINE_MAX_BYTES, true)` 生成结果；收满上限后遇到下一条匹配才置 `truncated=true` 并 `break`；文件打开/解压失败 `continue` 跳过，不使整体失败。
- 既有后端单测已覆盖：白名单符号链接、CRLF 锚定、行首 BOM、超长行 UTF-8 截断、非法正则、gzip 解压内容、恰好上限、`max_results=0`、文件枚举上限、Unicode 整词边界（`host.rs` 约 6927–7460 行）；e2e 覆盖工作区搜索打开文件与高亮。缺口是：没有多文件等价的并行/早停/性能验收测试与基线记录，现有实现在多文件与 `.gz` 场景完全串行。
- `SourceFile::open` 的成本（`crates/loglayer-core/src/source.rs`）：`File::open` + mmap + 64KiB 编码采样 `encoding::resolve_encoding` + `LineIndex::build`（完整扫描换行） + `content_fingerprint`（≤512KiB 全量 SHA-256；更大文件首尾 + 32×16KiB 采样窗口）。其中 `LineIndex::build` 的 `bom_len` 来自 `encoding::bom_length(data, sp.id)`（`source.rs:79-90`），`bom_len >= size` 时 `line_count=0`、`RawLineIter::from_start` 不产生任何行；工作区搜索只需要编码、换行模式、该 BOM 起始偏移与逐行字节/解码结果，不需要稀疏行目录与内容指纹。
- `crates/loglayer-core/src/parallel.rs` 提供受控 Rayon 线程池：`configure_worker_limit(1..=32)`、`current_worker_limit()`、`install(f)`；宿主 `main.rs:389` 启动时配置默认 worker=4，`SetWorkerConfig` 可运行时重建全局池（`host.rs:1611`）。`crates/loglayer-local` 已依赖 `tokio`，`loglayer-core` 已依赖 `rayon`。
- 约束：不改变任何对外功能语义（结果顺序、截断判定、上限、错误文案、`.gz` 行为、白名单边界）、不改协议/前端、不新增外部依赖、不升版本号、不发布。

### 基线测量（Phase 1，真实执行，临时程序/fixture 已清理）

环境：WSL Linux，`/tmp/opencode` 位于 `/dev/sdd` ext4，CPU Intel Core i5-13400（逻辑线程 16；宿主默认 worker=4），内存 11GiB，`rustc 1.101.0`，release 构建。测量程序是临时复刻 `search_workspace_impl` 核心循环的独立二进制（`loglayer-core` 路径依赖，未修改仓库代码）。

- Fixture：120 个文件，每文件 20,000 行，总大小 174MB（约 1.45MB/文件），查询 `ERROR`（普通文本、大小写不敏感、整词关闭），共 48,187 条匹配。
- 串行完整循环（`SourceFile::open` + `raw_lines` 匹配 + 命中行截断，预热后 3 次计时）：总耗时 `376.08 / 380.26 / 379.00ms`（复测 `391.77 / 386.80 / 386.53ms`）；open 阶段 `207.85–214.18ms`（占 `54.5–55.4%`），raw_lines 匹配阶段 `165.52–175.46ms`。
- open 阶段拆解：64KiB 编码检测 `2.45–2.57ms`；`LineIndex::build` 全文件扫描 `14.09–14.67ms`；其余约 `190ms` 为 mmap/文件系统与 `content_fingerprint` 采样 SHA-256（每文件约 544KiB，合计约 64MiB）。
- 对照原型（尚未入库，仅作方向/机制验证）：轻量串行（`resolve_encoding` + 直接按字节切行，不建索引/不算指纹）`164.74–171.07ms`（匹配数一致）；Rayon 并行完整循环（16 线程）`72.47–76.11ms`；轻量 mmap 扫描 + 受控并行（无截断全扫描）`27.80ms`（16 线程）/`45.69ms`（4 线程），相对串行 `343–356ms` 约 7.8–12.3×。

#### 早停机制原型测量（同 fixture，临时程序，Phase 1）

后续两套 fixture：`fixture1` 为上述 120 文件；`fixture2` 为 30 文件（43MB），`file_000` 无匹配、`file_001` 在前 10 行内有 2 条匹配、其余无匹配。串行 = 现有 host 逻辑；原型 = 轻量 mmap 扫描 + 自适应首文件窗口(1→W) + 共享 `AtomicBool stop` + FIFO worker 队列 + 按顺序归并，每 64 行检查一次 stop。

| 场景 | 串行 avg | 并行原型 avg（w=4 / w=16） | 串行 lines/opened | 并行 lines/opened（w=4 / w=16） |
|:-----|--------:|---------------------------:|------------------:|-------------------------------:|
| `fixture1` 全无匹配，max=5000 | 343–356ms | 45.69ms / 27.80ms | 2,400,000 / 120 | 2,400,000 / 120 |
| `fixture1` ERROR max=5000 | 38.9ms | 7.18ms / 7.48ms | 253,931 / 13 | 287,136 / 16（w=4）；384,800 / 28（w=16） |
| `fixture1` ERROR max=200（首文件即截断） | 2.45–2.51ms | 0.868ms / 1.139ms | 11,140 / 1 | 11,140 / 1 |
| `fixture1` ERROR max=1（首文件即截断） | 1.76–1.78ms | 0.185ms / 0.434ms | 101 / 1 | 101 / 1 |
| `fixture2` 第二文件截断 max=1 | 4.73–5.01ms | 1.874ms / 2.709ms | 20,010 / 2 | 23,146 / 5（w=4）；20,138 / 17（w=16） |
| `fixture2` ERROR max=200（无截断全扫） | 86.3–88.8ms | 12.15ms / 11.41ms | 600,000 / 30 | 600,000 / 30 |

- 初始原型直接对同批 W 个文件 `par_iter` 或 `ThreadPool::spawn`：`max_results=1` 且第二文件截断时会先把同批 16 个文件扫完（实测 opened=17、lines≈222k，而串行 20k）；且 Rayon 从池外 `spawn/spawn_fifo` 走全局 injector 呈 LIFO，低索引任务可能最后运行。改为“W 个常驻 worker 循环 + coordinator 外部线程维护 FIFO mpsc 任务队列 + 共享 stop 每 64 行检查 + 自适应首文件探测”后，`fixture2 max=1` 降到 20,138 行（w=16）/23,146 行（w=4），并显著快于串行；首文件即截断时只打开 1 个文件、行数与串行完全相同。
- `max=5000` 截断发生在第 13 文件附近，窗口内后续文件会被启动但会因 stop 在检查点退出，实测约 287k 行（w=4）仍远快于串行 39ms；`.gz` 由下述“前缀提交后才允许准备”门控保证不产生早截断之外的解压副作用。
- 结论：采用轻量 mmap 扫描 + 受控并行滑动窗口 + 自适应首文件探测 + FIFO 队列/共享 stop；单次早截断场景不劣化，全量扫描约 7.8–12.3× 加速。

## Goals / Non-Goals

**Goals:**

- 多文件工作区搜索在保持逐字段语义等价的前提下并行扫描文件，复用现有 `loglayer_core::parallel` 受控线程池与 worker 上限。
- 工作区搜索走轻量扫描路径，跳过不需要的 `LineIndex`/内容指纹，同时与 `SourceFile` 的编码检测、`bom_length`、行切分、解码、CR 去除、BOM、截断规则严格一致。
- 顺序确定 + 早停：文件按枚举顺序派发与归并；截断一旦由有序前缀确定即置共享停止标志，阻止新任务与 `.gz` 准备，已启动任务在有限检查点退出；结果与串行逐字段一致。
- 精确保持截断语义（含恰好上限、`max_results=0`、2000 文件上限）、空查询、非法正则、跳过错误文件、白名单、`.gz` 缓存与错误行为。
- 内存有界：只保存匹配跨度引用，最终内容只为实际返回的 ≤5000 条匹配生成。
- `.gz` 解压准备按源身份互斥/去重，且早截断时不触发无谓解压。

**Non-Goals:**

- 不改变工作区搜索的 RPC 协议、前端行为、`worker` 配置语义、结果字段与错误文案。
- 不新增服务端可取消 RPC、不把工作区搜索接入 `CancelToken`（当前 `SearchWorkspace` 无取消命令；保持既有 `spawn_blocking` 错误映射与客户端丢弃响应语义）。
- 不修改 `SourceFile::open`/watch/export 的指纹与索引行为；不改 `walk_workspace_files` 的枚举/白名单/上限规则。
- 不优化单文件搜索、图层管线或前端渲染；不做跨进程 gzip 缓存锁；不引入持久化缓存或新外部依赖。

## Decisions

### 1. 轻量扫描通道（核心新增，严格复用 `SourceFile` 语义）

在 `loglayer-core` 提供搜索专用最小 API（名称如 `ScanSource`，字段全部私有，仅暴露工作区搜索所需方法）：

- 打开文件并 mmap（空文件不映射），用与 `SourceFile::open` 完全相同的 `sample_len.min(65536)` + `encoding::resolve_encoding(None, sample)` 检测编码；失败返回错误，宿主按既有行为 `Skipped`。
- BOM 与行起始严格复用既有函数，不新写判定逻辑：
  - 直接调用 `encoding::bom_length(data, sp.id)`（与 `LineIndex::build` 第 82 行完全一致；`sp.id` 来自 `encoding::spec`）。
  - 抽取/共享 `source.rs` 的行遍历实现（`find_break` + `RawLineIter` 的行推进/末尾无换行/BOM 起始规则，可抽出私有 `LineWalker` 或给 `RawLineIter` 增加不依赖 `LineIndex` 的构造器）。当 `bom_len >= data.len()`（空文件、仅 BOM、BOM 等于内容长度）时与 `LineIndex::build` 的 `line_count = 0` + `RawLineIter::from_start` 一致，返回 0 行；BOM 字节不足/不匹配时 `bom_length` 返回 0，按同一行切分处理（含 UTF-16 LE/BE 两字节码元对齐换行）。
  - 行匹配沿用现有 `LineMatcher::matches_bytes_with_encoding`/`matches_text` 与 `ascii_compatible = line_break.len() == 1` 分支；解码复用 `encoding::trim_line_cr` + `encoding::decode_bytes`（与 `SourceFile::decode_line` 相同）；返回内容复用 `render::clean_and_truncate_line`。
- 最小暴露面：仅编码字符串、换行模式/是否单字节行分隔、迭代 `(0-based line, &[u8])`（或直接匹配跨度）、按字节跨度解码行内容；不暴露 `LineIndex`、`content_fingerprint`、`latest_timestamp`、`generation`、`path` 等无关字段，不增加面向测试的公共钩子。
- 不构建 `LineIndex`、不计算 `content_fingerprint`、不初始化搜索无关缓存。

理由：单独 API 避免把 `SourceFile` 改惰性索引影响 watch/export/图层等调用方；与 `SourceFile::open + raw_lines/decode_line` 的全编码/边界对拍测试作为不漂移门禁。

### 2. 滑动窗口并行 + FIFO 队列 + 共享停止标志 + 自适应首文件探测

- **不在既有 `parallel::install` 闭包内阻塞等待同池任务**：在 `loglayer-core::parallel` 增加 `spawn(f)`（配置了池则用该池 `ThreadPool::spawn`，否则 `rayon::spawn`），供工作区搜索把 **worker 循环任务** 投递到受控池；协调器/归并器运行在 `spawn_blocking` 的宿主线程（池外），通过本地 `mpsc` 通道与 worker 通信。避免 worker=1 或并发搜索时协调器占用池线程再等待池线程导致死锁。
- **worker 循环 + FIFO 任务队列**：每次搜索启动 `W = current_worker_limit().clamp(1,32)` 且不超过文件数的常驻 worker 任务（每任务从 `Arc<Mutex<mpsc::Receiver<Job>>>` 取作业——mpsc 队列 FIFO，低索引先被取走；任务结果经另一 mpsc 发回）。`Job` 含 `(文件索引, 原始路径)`；协调器严格按 `next_dispatch` 递增发送作业。worker 循环在作业通道关闭或 `stop` 置位时退出；任务体用 `catch_unwind` 包装并把 panic 转为错误结果，避免协调器永久等待。
- **自适应首文件探测**：初始窗口 `window = 1`，只派发第 0 个文件；该文件结果按序归并且未决定截断后，窗口扩大为 `W`。因此 `max_results=1/200` 等“首文件已足以截断”的场景只读取/打开第 0 个文件（与串行前缀一致，不触碰后续文件，不触发后续 `.gz`）。若首文件不足以截断，后续窗口按 W 并行；`worker=1` 时窗口始终为 1，退化为顺序逐个文件。
- **顺序归并与共享 `AtomicBool stop`**：协调器把返回结果按索引放入小型 pending 重排表，只按 `next_merge` 顺序归并（`Skipped` 结果也占位推进索引，保持枚举顺序与 2000 文件上限语义）。归并累计 `total`：
  - 当 `total` 未达上限：接收该文件跨度并生成内容（只对入选结果），跨度用完继续下一文件。
  - 当 `total == max_results` 且尚未遇到额外匹配：后续归并/后续文件只做“存在性探测”（每文件只需找到 ≥1 条匹配即返回一个跨度/标志），一旦观察到匹配置 `truncated=true` 并置 `stop=true`；全部扫完无匹配则 `truncated=false`（保留文件枚举上限的 `file_scan_truncated`）。
  - 一旦 `truncated=true`：协调器置 `stop=true`，不再派发新作业，丢弃后续结果，等待已派发任务在下一个检查点退出（有界）后返回。
- **停止检查粒度**：worker 在逐行循环中每 64 行（或 64KiB，取先到）以 relaxed 原子读检查 `stop`；同时每个文件任务开始打开/扫描前、`.gz` 准备前都先检查 `stop`。无截断并行场景每 64 行一次原子读相对逐行正则/memchr 开销可忽略（原型的全无匹配 16 线程 27.8ms 与无检查版本 27.4ms 基本一致）。
- **每个文件任务**：通过 `ScanSource::open`（失败→`Skipped`）扫描行并记录 `MatchSpan { line: 1-based, start, end }`（字节范围位于该任务持有的 mmap 上）；`spans` 最多 `max_results + 1`（`max=0` 时为 1），达到上限即停止扫描该文件（已足够证明全局截断/覆盖剩余预算）。任务结果携带 `ScanSource`（mmap）与跨度返回给协调器，批窗口内保留同一 mmap 生成入选行内容，避免二次读取与 TOCTOU，也不复制文件字节。
- **没有整批等待**：协调器每收到一条结果即可归并（按索引顺序），不等待整窗口完成；截断确定后可立即停止，不需要等待大文件扫完。对 `max=5000` 这类截断在窗口内的情况，已启动的后续文件在下一个 stop 检查点退出（实测 w=4 时 287k 行 vs 串行 254k 行，整体仍 7.18ms vs 38.9ms；输出与串行一致）。

### 3. `.gz` 并发准备：同源身份锁 + 按序门控，不改缓存语义

- 事实修正：`compressed.rs` 的 `source_id` 由 `canonicalize` 后路径字符串的 FNV-1a 哈希得到。**符号链接别名**规范化到同一路径 → 共享同一 `source_id` 与缓存目标；**硬链接**的规范化路径不同 → `source_id` 不同、缓存文件不同，不存在硬链接共享缓存/竞争。锁只针对真正共享同一缓存目标的同一规范化源身份。
- 提取/复用一个 `source_identity_key(source_path)`（或直接复用 `source_ids` 返回的 `source_id`/规范路径 key；统一 canonicalize 失败时回退 `source_path` 的既有规则），由 `source_ids` 与锁表共用，避免两套 canonicalize 回退差异。
- 在 `materialize_gzip_with_temp` 内（同时覆盖 workspace `.loglayer/decompressed` 与受管临时目录回退两条路径，以及 `prepare_in_dir`/`cleanup_stale`/写入/持久化全过程）先计算身份 key，再在进程内弱引用锁表获取该 key 的 `Arc<Mutex<()>>` 并持有到函数返回；公共 `materialize_gzip` 仅调用 `with_temp` 不重复加锁，`with_temp` 不递归调用自身/公共函数，无重入死锁。锁表为 `OnceLock<Mutex<HashMap<String, Weak<Mutex<()>>>>>`：加入时清理失效 Weak 项，取出时 upgrade/插入新锁；表锁只在查找/插入瞬间持有，不跨 I/O 或源锁持有。
- 同一源并发 prepare：第一个持锁解压并发布缓存，其余等待后看到既有普通缓存文件直接复用（只解压一次）；不同源使用不同锁并行解压。`source_ids` 的内容指纹 + 文件身份快照键、`cleanup_stale` 只清理同源旧条目并保留当前目标、`managed_dir` 安全回退/符号链接防线均不变。
- **搜索层按序门控 `.gz`**：协调器只有在所有索引 `< j` 的文件都已提交归并且未截断（或处于上限后的存在性探测且仍未找到匹配）时，才把 `.gz` 路径 `j` 派发给 worker；即 `.gz` 解压准备顺序/范围与串行尽早停止的位置一致，首文件早截断不会触发后续 `.gz` 解压或缓存写入。非 `.gz` 文件仍可在窗口内并行扫描。同源 `.gz` 在单次搜索内因门控本来就不会并发准备；跨并发搜索由上述身份锁保护。
- **在 Rayon worker 内阻塞等锁的评估**：可接受。每个搜索同时最多一个 `.gz` 准备任务在途（门控），跨搜索共享同一源时后到者在锁上等待，但持锁者本身已是正在运行的池任务且解压不依赖其他池任务，锁为单层无嵌套，无环路死锁；最坏等待时间为一次解压时长，之后直接复用缓存。若未来大量不同请求反复等同一大 `.gz`，可再引入异步/协调器侧准备，但当前 worker 上限 1..=32 且挂起有界，不增加复杂度。

### 4. 替代方案对比

| 方案 | 描述 | 预期收益（基线 fixture） | 问题/结论 |
|:-----|:-----|:-----------------------|:----------|
| A. 仅 Rayon 并行整批 | 保留 `SourceFile::open`，每批 W 文件 `par_iter` 完再合并 | 串行原型的并行循环 72–76ms（~5×） | 每个文件仍付 55% open 开销；早截断要等整批完成且会扫完后续文件；否决（被 D 取代） |
| B. 仅轻量扫描（串行） | 去索引/指纹，单线程扫描 | 165–171ms（~2.2×） | 未利用多核；天花板低 |
| C. 复用已打开会话/缓存 | 从 `AppState` 复用已打开 `SourceFile` | 理论节省打开开销 | 会话可能 cutoff/旧版本/已过滤，与磁盘最新内容不一致，改变结果语义；锁竞争/内存驻留高；否决 |
| D. 混合（选定） | 轻量 mmap 扫描 + 滑动窗口 FIFO worker + 顺序归并 + stop 早停 + 自适应首文件 + `.gz` 身份锁/按序门控 | 原型：全无匹配 27.8ms（w=16）/45.7ms（w=4）；首文件早截断 0.19–1.14ms 不劣化；第二文件截断约 1.9–2.7ms | 兼顾语义等价、早停、有界内存与多核；轻量 API 需对拍测试防守漂移 |
| E. 全量 `par_iter().map().collect()` | 并行扫描全部文件后统一合并 | 类似 A/D | 截断后仍扫描并缓存所有文件结果，内存/CPU 无界放大；否决 |
| F. 复用 `search_lines_bitmap`/`PlanResult` | 每文件跑完整位图搜索管线 | 复用成熟检索 | 仍需完整索引/源打开，位图/计划对按序截断无帮助、开销更大；否决 |

### 5. 正确性、线程池/取消、错误与内存语义

- **顺序**：协调器按 `next_dispatch` 递增派发，FIFO 作业队列；结果按索引重排后严格按 `next_merge` 归并；文件内跨度为行扫描顺序；不排序路径，不按完成时间排序。归并前保留该文件的 `ScanSource`（同一 mmap）生成内容。
- **截断**：只有实际观察到第 `max_results+1` 条匹配（当前文件或后续存在性探测）才置 `truncated`；恰好等于上限且后续无匹配时继续探测至结束并返回 `false`。`max_results=0` 首次匹配即触发 `truncated=true` 且结果为空，无匹配返回 `false`；文件超过 2000 由 `walk_workspace_files` 返回 `file_scan_truncated` 并在最终结果保留。
- **线程池与并发**：新增 `parallel::spawn` 每次从 `POOL` 读取当前 `Arc<ThreadPool>` 后 `spawn`（未配置用 `rayon::spawn`）；`configure_worker_limit` 运行时替换 `POOL` 时，已启动 worker 任务保留旧池 Arc 并正常结束，新搜索使用新池；并发多个工作区搜索各自持有独立通道/stop/pending/结果，无共享可变搜索状态，结果不串扰。协调器在 `spawn_blocking` 线程（非池 worker），worker 任务不调用 `install` 等待其他池任务，无嵌套阻塞/死锁。worker 循环阻塞等待本搜索作业通道属于空闲等待；其数量受 `current_worker_limit()` 约束，搜索结束/中止 drop 作业通道后退出。
- **取消/客户端丢弃**：RPC 无服务端取消命令，客户端 abort/丢弃响应后 `spawn_blocking` 仍执行至完成或早停；所有状态局部、搜索结束即释放；不新增跨请求全局可变状态（仅 `.gz` 弱引用锁表，单层锁）。协调器在截断后等待已派发 worker 在下一个检查点退出，期间不受其他请求影响。
- **错误**：根目录校验、空查询短路、正则编译仍在枚举/扫描前；错误类型/文案不变；单文件 open/编码失败/损坏 `.gz` 返回 `Skipped` 并占位推进索引；worker panic 被捕获转为失败结果并由协调器映射内部错误，避免永久等待；`spawn_blocking` join 错误映射保持原样。
- **白名单/安全**：`resolve_allowed_path` 仍在 RPC 层处理根目录；`walk_workspace_files` 不跟随符号链接条目（`DirEntry::metadata` 语义）不变；轻量扫描只打开枚举路径，不新增访问。
- **内存上限**：最终结果 ≤ `min(max_results,5000)` 条、每条内容 ≤10000 字节 + 截断标记（≈50MB 量级，与现有上限一致）；每个任务跨度 ≤ `max_results+1` 条 × 约 16–24 字节（约 ≤120KB/文件）；窗口活跃任务 ≤W≤32，pending ≤W；只保留入选结果的解码字符串；不整读文件、不复制 mmap 数据；gz 解压保持磁盘流式 16KiB 缓冲。
- **worker=1**：窗口始终 1，自适应探测相同，单个 worker 循环按 FIFO 顺序逐个取文件；无额外语义差异，仅增加每文件一次通道收发，实测无匹配全扫轻量串行 165–171ms 级别，不劣于串行 SourceFile 路径。
- **兼容性**：不改协议字段/生成类型/前端；不升版本号。

## Risks / Trade-offs

- [轻量扫描与 `SourceFile` BOM/行语义漂移] → BOM 只调用 `encoding::bom_length(data, sp.id)`，行遍历抽取/复用 `find_break`/`RawLineIter`；表驱动对拍覆盖空文件、仅 BOM、BOM 长于/不完整内容、UTF-16 BOM、多编码、LF/CRLF、末尾无换行、行首/行尾 CR、超长行。
- [早截断后窗口内已启动的非 `.gz` 文件仍有有限额外扫描/打开] → 自适应首文件探测覆盖首文件早截断；已启动任务每 64 行/64KiB 检查 stop 并在检查点退出（实测 w=4/16 仅增加约 0–3k 行或 287k vs 254k 行且总耗时远低于串行）；结果丢弃不影响顺序/内容；`.gz` 按序门控保证无额外解压/缓存副作用。
- [全命中/大 max_results 内存] → 仅存跨度引用（每文件 ≤max_results+1），窗口 ≤32；内容只为实际输出 ≤5000 条生成。
- [`.gz` 弱引用锁表泄漏/死锁/跨搜索阻塞] → Weak 表清理 + 单层锁 + 覆盖 workspace/fallback 全流程；搜索按序门控使单搜索同时至多一个 gz 准备；持锁者为运行中任务无环；测试覆盖同源只解压一次、不同源并行、锁表回收、现有缓存一致性。
- [线程池切换/并发搜索死锁或结果串扰] → 协调器不在池 worker 内阻塞；新增 `parallel::spawn` 使用当前池 Arc；每搜索局部通道/状态；worker=1 退化顺序；并发搜索/切换池测试。
- [Windows 同时打开 W 个 mmap 句柄] → W≤32，窗口任务结束/丢弃即释放。
- [性能测量噪声] → 基线记录环境/原始数字；验收按固定口径测宿主完整路径并写入 `design.md` 或 `docs/BENCHMARKS.md`；常规单测不做脆弱绝对耗时断言。

## Adversarial Review（先假设方案是错的）

| 攻击点 | 质疑 | 应对/证据 |
|:-------|:-----|:----------|
| 早停回归（Q1） | W 窗口仍会在首文件截断时打开/扫描后续文件、触发 `.gz` 解压 | 自适应首文件窗口=1：首文件截断只打开 1 个文件（实测 max=1/200 opened=1、行数同串行）；共享 stop 每 64 行检查使中间截断的后续文件快速退出（fixture2 max=1：20,138/23,146 行 vs 串行 20,010，耗时 1.9–2.7ms vs 4.7–5.0ms）；`.gz` 按序门控只在前面前缀提交后派发，首/中截断不触发后续解压；验收基准覆盖 max=1/200 |
| 结果顺序 | 并行完成顺序/FIFO 调度导致乱序 | 协调器按索引递增派发 + mpsc FIFO 作业队列 + pending 按 `next_merge` 归并；测试 worker=1 与 N 逐字段相等 |
| Rayon 池外 spawn 顺序 | `spawn/spawn_fifo` 从池外走全局 injector 为 LIFO，低索引可能最后跑 | 原型实测确认该问题（早期版本 fixture2 max=1 扫 222k 行）；改用自有 FIFO 作业队列 + 常驻 worker 循环，低索引先派发先取；worker 由 `parallel::spawn` 投递 |
| 池死锁（Q5） | `install` 内阻塞等待同池任务在 worker=1/并发时死锁 | 协调器在 `spawn_blocking` 线程，不在池内；worker 循环不调用 `install`/不等待其他池任务；`parallel::spawn` 仅投递任务；worker 循环队列关闭即退出 |
| 截断边界 | 恰好第 N 条后还有不匹配文件误报；`max_results=0` 改变 | 实际观察到额外匹配才置 truncated；存在性探测至匹配或耗尽；保留现有 exact-limit/zero 测试并加并行变体 |
| 内容与行号 | 跨度后解码与 `SourceFile` 不同/文件被改写 | 窗口内保留同一 mmap `ScanSource`，解码复用 `trim_line_cr`/`decode_bytes`/`clean_and_truncate_line`；对拍覆盖 |
| BOM/编码（Q2） | 复制 BOM 逻辑导致仅 BOM/UTF-16/短 BOM 语义偏差 | 直接调用 `encoding::bom_length(data, sp.id)`，行遍历抽共享 helper；`bom_len >= len` 无行；`resolve_encoding` 失败跳过；spec/tasks 补齐仅 BOM、BOM 长于/不完整内容、UTF-16 BOM 场景 |
| `.gz` 锁键/竞态（Q3） | 锁键与 `source_ids` 不一致；硬链接共享缓存描述错误；未覆盖 fallback；重入死锁；worker 阻塞 | 复用同一身份 key 函数、锁置于 `materialize_gzip_with_temp` 覆盖 workspace/fallback 全过程且只锁一次；修正硬链接不共享缓存；弱引用回收；同源只解压一次/异源并行/锁表回收测试；单层锁持锁者运行中无环，阻塞有界可接受 |
| 白名单 | 并行 mmap 跟随符号链接逃逸 | `walk_workspace_files` 不产出符号链接条目，根路径解析不变；现有符号链接测试保留 |
| 最坏内存 | 2000 文件各命中 5000 行 OOM | 每文件只存 ≤max_results+1 跨度（~120KB），窗口 ≤32；内容只为输出 ≤5000 条生成 |
| 错误/Skipped 顺序 | 跳过文件改变后续索引/顺序/上限 | `Skipped` 结果按索引占位并推进 `next_merge`；文件枚举上限与白名单逻辑不变；加混合错误测试 |
| 性能论证（Q4） | 原型数字不等于宿主实际、可能小文件更差 | 基线/原型仅作机制决策；Phase 2 用宿主完整路径按固定 fixture/口径复测 w=1 与默认 worker=4（及可选 w=16）、早截断/无匹配/混合 gz 并写入 design/BENCHMARKS；不写脆弱绝对耗时单测 |

## Migration Plan

无数据/协议迁移。改动集中在核心轻量扫描 API、`parallel::spawn`、`.gz` 并发准备保护与宿主 `search_workspace_impl`；回滚即还原这些模块改动（无持久化格式/配置变化）。Phase 2 先写红测（对拍/等价/早停/并发/上限），再实现至绿，最后按固定口径测宿主性能并记录；不升版本号、不发版、不归档。

## Open Questions

- `.gz` 解压并发度：当前按序门控使单搜索同时至多一个 `.gz` 解压（与串行同一副作用顺序），跨搜索不同源可并行；若后续混合大 `.gz` 基准显示解压成为瓶颈，可在不改变早停副作用的前提下评估受限并行预取。
- 轻量扫描 API 最终命名与是否同时暴露匹配跨度 helper，按 `source.rs` 现有公开 API 最小化实现（字段私有、不暴露无关信息、不加测试专用公开钩子）。
- 运行时可配置 `worker` 与系统默认并行度在验收表里同时记录（宿主默认 `main.rs` 为 4；worker=1 作为顺序基线）。
