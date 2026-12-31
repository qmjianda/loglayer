## ADDED Requirements

### Requirement: 工作区搜索并行执行与串行语义等价

`search_workspace` MUST 在保持既有功能语义完全不变的前提下并行扫描工作区文件：并行度 MUST 受引擎 worker 配置上限约束（复用 `loglayer_core::parallel` 受控线程池与 `current_worker_limit()`，1..=32 线程），文件匹配 MUST 按文件枚举顺序派发并按枚举顺序归并（不得按完成时间排序），同一文件内匹配行号 MUST 严格递增。并行实现 MUST NOT 读取白名单外路径、改变 `.gz` 解压缓存行为、或新增对外可观察的错误类型。搜索结果 MUST 与同一文件集合上的串行基线逐字段一致（`root`、`query`、`files` 顺序、`path`/`name`、`line`、`content`、`total`、`truncated`；`duration_ms` 除外）。

#### Scenario: 多文件并行结果与串行基线逐字段一致

- **WHEN** 工作区包含多个普通日志文件（含无命中文件、多命中文件、CRLF/超长行/BOM/非 UTF-8 编码文件），分别以 worker 上限 1 与大于 1 执行同一查询
- **THEN** 两种配置返回的 `root`、`query`、`files` 数组顺序与每个文件的 `path`/`name`/`matches`（`line`、`content`）及 `total`、`truncated` 完全相同
- **AND** 文件顺序与 `walk_workspace_files` 枚举顺序一致，每个文件内匹配行号严格升序，不随线程调度变化

#### Scenario: 轻量扫描与完整行索引语义一致（含 BOM 边界）

- **WHEN** 分别用完整 `SourceFile::open + raw_lines/decode_line` 路径与工作区搜索使用的轻量扫描路径处理同一批文件，覆盖空文件、仅 BOM、BOM 长于/不完整内容、UTF-16 LE/BE BOM、UTF-8/UTF-16 LE/BE/GBK/Big5/Shift_JIS/Windows-1252、LF/CRLF、末尾无换行、多字节字符、行尾 CR、行首 BOM、超长行
- **THEN** 两者识别出的编码、换行模式与 BOM 起始偏移相同（轻量路径 MUST 复用 `encoding::bom_length(data, spec.id)` 与 `SourceFile` 的行切分规则，不得自行复制 BOM 判定逻辑）
- **AND** 空文件、仅 BOM 与 `bom_len >= 文件长度` 的文件两者均产生 0 行；BOM 字节不足/不匹配时 `bom_len == 0` 且逐行结果一致；`resolve_encoding` 失败的文件两者均按打开失败跳过
- **AND** 逐行内容、行号、匹配结果及 `clean_and_truncate_line` 后的返回内容完全相同

#### Scenario: 截断语义与顺序保持

- **WHEN** 工作区多个文件合计匹配数恰好等于 `max_results` 且无更多匹配
- **THEN** 返回 `total == max_results` 且 `truncated == false`
- **WHEN** 工作区匹配数超过 `max_results`
- **THEN** 返回按文件枚举顺序与行号顺序取得的前 `max_results` 条匹配并返回 `truncated == true`，不包含后续文件的匹配
- **AND** 即使并行任务完成顺序不同，截断位置与被截断的结果集合与串行实现一致

#### Scenario: 请求零上限与空查询

- **WHEN** 查询为空字符串
- **THEN** 不枚举或读取文件，直接返回 `files: []`、`total: 0`、`truncated: false`、`duration_ms: 0`，并保留 `root` 与 `query`
- **WHEN** 工作区存在匹配行且请求 `max_results = 0`
- **THEN** 返回 `files: []`、`total: 0`、`truncated: true`
- **WHEN** 工作区不存在匹配行且请求 `max_results = 0`
- **THEN** 返回 `files: []`、`total: 0`、`truncated: false`（若文件枚举本身超过 2000 上限仍须为 `true`）

#### Scenario: 非法正则与根目录错误不被并行化改变

- **WHEN** `regex=true` 且查询为非法表达式 `[`
- **THEN** 在扫描任何文件前返回 `InvalidInput` 错误，消息包含“搜索表达式无效”及解析细节
- **WHEN** 根目录为空、不存在或不是目录
- **THEN** 返回 `InvalidInput` 错误且不启动并行扫描

#### Scenario: gzip 与跳过文件行为等价

- **WHEN** 工作区含有效 `.gz`、损坏 `.gz`、不可读文件、含非法编码/无法打开的文件及普通命中文件
- **THEN** 有效 `.gz` 按受管缓存解压后匹配，结果使用原始 `.gz` 路径与文件名、解压文本的 1-based 行号与命中内容；损坏或无法处理的文件被跳过且不使整体搜索失败，其余命中仍按顺序完整返回
- **AND** `.gz` 源内容变化（包括同大小同 mtime 改写）仍生成新解压缓存，未变化时复用缓存，`.loglayer` 符号链接/不可写回退等既有安全边界保持不变
- **AND** 多个符号链接路径规范化到同一 `.gz` 源或并发准备同一 `.gz` 缓存时不得发生缓存竞争、重复错误跳过或残留损坏结果；缓存锁键 MUST 复用 `source_ids` 的同一源身份规则并覆盖 workspace 与受管临时目录回退全流程，硬链接因规范化路径不同拥有独立缓存（不得假设共享缓存）；同一源并发 prepare 只解压一次、不同源仍并行、弱引用锁表在无等待者/持有者后可回收不泄漏
- **AND** 搜索层 `.gz` 准备按文件枚举前缀顺序门控：只有前序文件已提交且未决定截断时才允许准备后续 `.gz`

#### Scenario: 白名单与符号链接边界不变

- **WHEN** 配置 allowed-root 为工作区目录且工作区内存在指向白名单外文件或目录的符号链接
- **THEN** 并行扫描仍不读取、不展开白名单外目标，结果不包含白名单外内容

#### Scenario: 资源上限与并行度约束

- **WHEN** 工作区可搜索文件数超过 2000 或请求 `max_results` 超过 5000
- **THEN** 最多枚举并扫描 2000 个文件、最多返回 `min(max_results, 5000)` 条匹配，结果可能不完整时 `truncated == true`，恰好等于上限且无更多文件/匹配时不误报
- **AND** 并发线程数不超过当前生效的 worker 上限（`configure_worker_limit` / 默认并行度），同一进程内多次搜索或并发多个搜索请求不会因并行执行产生跨请求结果串扰、死锁或全局可变搜索状态泄漏
- **AND** worker=1 时退化为顺序逐个文件处理且结果/错误语义与多 worker 一致；动态切换 `configure_worker_limit` 时运行中搜索正常完成、新搜索使用新上限
- **AND** 单个文件的匹配暂存与结果内容受 `max_results`/行内容 10000 字节截断契约约束，不在 `max_results` 之外无界累积匹配内容

### Requirement: 工作区搜索早停与副作用边界

`search_workspace` MUST 采用顺序确定且可早停的并行调度：文件按枚举顺序派发与归并，首次文件（自适应探测窗口=1）结果决定是否扩大窗口；一旦有序前缀确定 `truncated=true`，协调器 MUST 立即通过共享停止标志阻止新文件派发，已启动的扫描任务 MUST 在有限检查点（每 ≤64 行或 ≤64KiB 先到者）退出并丢弃结果；后续尚未到达前缀提交位置的 `.gz` MUST NOT 开始解压/写缓存，不得产生串行截断点之外的新缓存副作用。

#### Scenario: 首文件即可早截断时不触碰后续文件

- **WHEN** `max_results=1` 或 `max_results=200`，且枚举顺序中的第一个文件已包含足以判定截断的匹配（有 `max_results+1` 条匹配），后续文件包含大文件与 `.gz`
- **THEN** 返回结果与串行前 `max_results` 条逐字段一致且 `truncated=true`
- **AND** 只打开/扫描第一个文件，后续普通文件不打开不扫描，后续 `.gz` 不被解压、不写入 `.loglayer/decompressed` 或受管临时目录缓存
- **AND** 宿主完整路径基准（同 fixture）中 `max_results=1/200` 首文件早截断耗时不得劣化于串行基线（见 design.md 测量口径）

#### Scenario: 中间文件确定截断时后续任务快速停止

- **WHEN** 前序文件无匹配、第 k 个文件（k>0）在前若干行内足以判定 `max_results=1` 截断，后续文件包含普通大文件与 `.gz`
- **THEN** 结果与串行逐字段一致；窗口内已启动的后续普通文件扫描 MUST 在下一个停止检查点退出而非跑完整文件（允许停止标志可见前已完成的小文件，但其结果 MUST 被丢弃）；后续 `.gz` 在更早前缀提交前不得开始解压
- **AND** 宿主完整路径基准中该场景耗时不得劣化于串行基线；早停行为不依赖测试专用公共钩子或脆弱绝对耗时断言

#### Scenario: 无截断最坏扫描不与早停机制冲突

- **WHEN** 工作区全部文件均无匹配（最坏全量扫描）或全命中但未达截断
- **THEN** 并行实现仍返回与串行逐字段一致的结果，`truncated` 判定正确
- **AND** 停止检查（每 64 行/64KiB 原子读）不得造成相对纯并行扫描的显著回退；单测不写脆弱耗时断言，验收以宿主完整路径基准记录
