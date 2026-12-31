# workspace-search Specification

## Purpose
让用户一次搜索整个工作区，并从结果直接打开对应文件行，补足当前仅支持单文件搜索的缺口。
## Requirements
### Requirement: 后端工作区搜索

系统 SHALL 提供工作区搜索接口，使用本地 ripgrep 搜索指定工作区根目录，并按文件分组返回匹配行。

#### Scenario: 跨文件搜索

- **WHEN** 工作区内两个文件都包含查询词
- **THEN** 返回结果按文件分组，包含绝对路径、文件名、1-based 行号和行内容
- **AND** 总匹配数不超过请求上限

#### Scenario: 搜索选项

- **WHEN** 用户启用正则、区分大小写或全字匹配
- **THEN** 后端按对应 ripgrep 参数执行搜索
- **AND** 关闭区分大小写时大小写不敏感

#### Scenario: 结果上限

- **WHEN** 匹配数超过 `max_results`
- **THEN** 返回前 `max_results` 条并标记 `truncated: true`
- **AND** 不继续输出剩余匹配

#### Scenario: 工作区不可用

- **WHEN** 根目录不存在或不是目录
- **THEN** 返回可读的错误信息，而不是 500

### Requirement: 工作区搜索视图

系统 SHALL 提供独立的工作区搜索侧栏视图，不覆盖当前文件的搜索状态；支持 `Ctrl/Cmd + Shift + F` 和命令面板打开。

#### Scenario: 打开视图并搜索

- **WHEN** 用户打开工作区搜索视图并输入关键词回车
- **THEN** 显示加载状态，随后按文件分组展示结果
- **AND** 命中文本高亮

#### Scenario: 无工作区或无结果

- **WHEN** 尚未打开工作区
- **THEN** 提示先打开工作区文件夹
- **WHEN** 查询无匹配
- **THEN** 显示“没有找到匹配”的空态

#### Scenario: 点击结果跳转

- **WHEN** 用户点击某条匹配
- **THEN** 系统打开该文件（已打开则激活）并定位到对应行
- **AND** 文件尚未加载完成时，在加载完成后执行跳转

### Requirement: 搜索错误与截断提示

系统 SHALL 在工作区搜索失败时显示错误和重试入口；结果被截断时显示“仅显示前 N 条”。

#### Scenario: 搜索失败

- **WHEN** 后端返回错误或请求失败
- **THEN** 显示错误文案和重试按钮，不清空用户输入

#### Scenario: 结果被截断

- **WHEN** 后端返回 `truncated: true`
- **THEN** 结果底部提示结果已截断，建议缩小范围或关键词

### Requirement: 工作区搜索请求控制

系统 SHALL 取消上一次未完成的工作区搜索，并在加载中忽略重复 Enter 提交；结果点击在文件存在过滤层时 SHALL 通过 physical→visual 转换定位。

#### Scenario: 重复提交

- **WHEN** 搜索加载中用户再次按 Enter
- **THEN** 不发起第二个并发请求

#### Scenario: 取消旧请求

- **WHEN** 新搜索开始时旧搜索仍在途
- **THEN** 旧请求被 abort，旧响应不覆盖新结果

#### Scenario: 过滤文件定位

- **WHEN** 工作区结果指向一个启用了过滤层的已打开文件
- **THEN** 点击后定位到该 physical 行对应的可见位置

### Requirement: 大结果集离屏渲染

系统 SHALL 对工作区搜索结果行使用浏览器离屏渲染提示（`content-visibility: auto`），减少大量结果时的布局/绘制开销。

#### Scenario: 1000 条结果

- **WHEN** 工作区搜索返回大量结果
- **THEN** 屏幕外结果行不参与完整布局与绘制
- **AND** 滚动到结果时仍可正常点击

### Requirement: 工作区搜索视图状态保持

系统 SHALL 在工作区搜索视图被其他侧栏视图替代或应用打开帮助文档时保留当前查询、搜索配置与结果；返回工作区搜索视图后 SHALL 恢复此前状态，不得因组件卸载而清空。

#### Scenario: 切换侧栏视图后恢复

- **WHEN** 用户在工作区搜索中执行查询并得到结果
- **AND** 切换到资源管理器或普通搜索视图后再切回工作区搜索
- **THEN** 输入框仍显示原查询与配置
- **AND** 结果列表仍显示原匹配，不需要重新搜索
- **AND** 切换工作区根目录后状态重置

#### Scenario: 打开帮助时侧栏保持

- **WHEN** 用户在工作区搜索有结果时点击“帮助与 API”
- **THEN** 主内容区域显示帮助文档
- **AND** 侧栏仍显示此前的工作区搜索视图与结果

### Requirement: 工作区搜索跳转高亮

系统 SHALL 在用户点击工作区搜索结果后，将产生该结果的查询词与搜索配置应用到目标文件的面板级搜索状态，并定位到对应物理行；目标行与命中文本 SHALL 可见高亮。

#### Scenario: 跳转后命中词高亮

- **WHEN** 用户点击一条内容为 `ERROR timeout` 的工作区搜索结果
- **THEN** 系统打开该文件并定位到对应行
- **AND** `ERROR` 在日志视图中以搜索高亮样式显示
- **AND** 目标行以当前行样式高亮

#### Scenario: 已打开的后台文件

- **WHEN** 目标文件已在其他标签页打开但未激活
- **THEN** 点击结果激活该标签页并应用同样的高亮与定位
- **AND** 不覆盖其他标签页的搜索状态

### Requirement: 工作区搜索错误表达式反馈

系统 SHALL 在用户以正则模式提交非法表达式时显示可读错误与重试入口，不得显示“没有找到匹配”的空态。

#### Scenario: 非法正则表达式

- **WHEN** 用户开启正则并搜索 `[`
- **THEN** 视图显示包含“正则/表达式无效”语义的错误信息
- **AND** 保留用户输入与当前搜索配置
- **AND** 提供重试入口

### Requirement: 工作区匹配行解析健壮性

系统 SHALL 依据结构化的 ripgrep 匹配记录解析文件路径、1-based 行号与行内容；当文件路径或行内容包含冒号等分隔字符时，路径、行号和内容不得错位。

#### Scenario: 路径或内容含冒号

- **WHEN** 工作区中的文件名或匹配行内容包含 `:`
- **THEN** 返回结果的路径、行号和内容仍分别正确
- **AND** 点击结果仍能定位到正确行

### Requirement: 工作区搜索覆盖 gzip 日志的解压内容

`search_workspace` MUST 对根目录下的 `.gz` 日志先解压到受管缓存（优先工作区 `.loglayer/decompressed/`，不可写时回退受管临时目录），再按解压后的文本行进行匹配：返回的文件分组 MUST 使用原始 `.gz` 路径与文件名，`line` 为解压文本的 1-based 行号，`content` 为解压文本命中行；损坏或无法解压的 `.gz` MUST 被跳过而不使整个搜索失败。

#### Scenario: 命中 gzip 日志解压内容

- **WHEN** 工作区根目录含 `app.log.gz`，解压后第 2 行为 `needle in gzip log`，用户搜索 `needle`
- **THEN** 结果恰好包含 1 条命中，文件路径以 `app.log.gz` 结尾、名称为 `app.log.gz`
- **AND** 命中行号为 2 且行内容包含 `needle in gzip log`

#### Scenario: 损坏的 gzip 不影响其他文件

- **WHEN** 目录同时含损坏的 `.gz` 与包含查询词的普通 `.log`
- **THEN** 损坏 `.gz` 被跳过，普通 `.log` 的命中仍正常返回

#### Scenario: 白名单内符号链接不泄漏外部内容

- **WHEN** 配置 allowed-root 为工作区目录，目录内存在指向白名单外日志文件或目录的符号链接
- **THEN** 工作区搜索与递归日志列表不读取/不展开白名单外的文件内容与目录项

### Requirement: 工作区搜索非法正则返回可读中文错误语义

`search_workspace` 在 `regex=true` 且查询表达式无法编译时 MUST 返回 `InvalidInput` 错误且 `message` 包含中文“搜索表达式无效”及原始解析细节，使前端错误态保留输入/配置并提供重试入口，而不是只显示底层英文 `regex parse error`。合法表达式、普通文本查询与其它错误（目录不存在等）行为保持不变。

#### Scenario: 非法正则表达式

- **WHEN** 用户开启正则并提交 `[`
- **THEN** `SearchWorkspace` 返回 `InvalidInput` 错误
- **AND** 错误消息包含“搜索表达式无效”语义与正则细节
- **AND** 前端工作区搜索面板显示错误文案与重试按钮，保留用户输入与配置

#### Scenario: 合法正则不受影响

- **WHEN** 用户以正则 `ERROR\\d+` 搜索工作区
- **THEN** 搜索正常返回文件分组匹配结果

### Requirement: 工作区搜索截断标记仅在实际超出上限时置位

`search_workspace` 在匹配数恰好等于 `max_results` 且工作区（含当前文件剩余行与其它文件）没有更多匹配时 MUST 返回 `truncated: false`；仅当收满 `max_results` 后确实发现下一条匹配 MUST 返回前 `max_results` 条并置 `truncated: true`。MUST NOT 仅因上限已达到且后面还有不匹配行/无命中文件就误报截断。

#### Scenario: 恰好等于上限无误报

- **WHEN** 工作区含 2 条匹配的日志与无命中日志，查询 `max_results=2`
- **THEN** 返回 `total=2` 且 `truncated=false`

#### Scenario: 实际超出上限标记截断

- **WHEN** 工作区含 2 条匹配，查询 `max_results=1`
- **THEN** 返回 `total=1` 且 `truncated=true`

### Requirement: 工作区搜索资源上限与不完整结果提示

`search_workspace` MUST 尊重请求的 `max_results=0` 语义（不返回任何匹配），并在存在匹配或工作区文件数超过服务端枚举上限（2000）导致结果可能不完整时 MUST 返回 `truncated: true`；恰好达到上限且没有更多匹配/文件时 MUST NOT 误报截断。前端工作区搜索视图在 `truncated: true` 且总匹配数为 0 时 MUST 显示结果可能不完整的提示，不得只展示误导性的「没有找到匹配」空态。

#### Scenario: 请求零上限

- **WHEN** 日志含匹配行，用户通过 RPC 请求 `max_results=0`
- **THEN** 返回 `total=0` 且不包含文件分组
- **AND** 因仍有匹配未返回而标记 `truncated=true`
- **AND** 工作区没有匹配时 `max_results=0` 返回 `truncated=false`

#### Scenario: 文件枚举达到上限

- **WHEN** 工作区包含超过 2000 个可搜索日志文件且查询仍有命中
- **THEN** 最多扫描前 2000 个文件并返回其中匹配
- **AND** 结果必须标记 `truncated=true`，不得静默遗漏其余文件
- **AND** 恰好 2000 个文件且无更多文件时不误报截断

#### Scenario: 零结果但结果不完整的前端提示

- **WHEN** 工作区搜索返回 `files: []`、`total: 0`、`truncated: true`
- **THEN** 视图显示「没有找到匹配」的同时显示「部分文件未搜索，结果可能不完整」提示

### Requirement: 工作区匹配行内容按统一字节上限截断

`search_workspace` 返回的每条匹配行 `content` MUST 经共享行内容截断契约处理：移除 CR、行内 LF 替换为空格，按 UTF-8 字符边界最多保留 10000 字节，并在发生截断时追加 `... [truncated]`；未超过上限的行内容与行首 BOM 字符 MUST 保持原样。该行为 MUST 与渲染/导出的 10000 字节截断契约一致，避免超长日志行导致响应与界面无界放大。

#### Scenario: 超长 ASCII 匹配行截断

- **WHEN** 工作区日志某行包含 10000 字节以上的 ASCII 内容并命中查询
- **THEN** 返回的 `content` 仅包含前 10000 字节并追加 `... [truncated]`
- **AND** `line` 仍为正确的 1-based 物理行号

#### Scenario: 多字节 UTF-8 边界截断

- **WHEN** 超长匹配行由 3 字节中文字符组成且第 10000 字节落在字符内部
- **THEN** 截断结果回退到最近 UTF-8 字符边界（9999 字节）并追加 `... [truncated]`
- **AND** `content` 为合法 UTF-8 且长度不超过截断上限加标记

#### Scenario: 短行与行首 BOM 不受影响

- **WHEN** 匹配行长度未超过 10000 字节（含行首 `U+FEFF` 字符）
- **THEN** `content` 与原始解码行内容一致，不追加截断标记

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

