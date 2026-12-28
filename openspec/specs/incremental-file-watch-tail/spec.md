# incremental-file-watch-tail Specification

## Purpose
让用户在分析持续写入的本地日志时，无需重新打开文件便能读取新内容，并能在实时追踪与历史排查之间自由切换。文件轮转或暂时不可读时，清楚说明当前视图的数据状态，避免误把旧日志当作实时结果。

## Requirements

### Requirement: 对追加写入增量刷新

系统 SHALL 在原文件内容未被改写且仅有尾部追加时，增量索引新增内容，不重新扫描已确认完整的历史行来构建行索引。刷新后，行文本、物理行号和总行数 SHALL 与重新打开同一版本文件所得结果一致。

#### Scenario: 大文件连续追加

- **WHEN** 已索引的大文件在相邻两次刷新之间被分多次追加，原文件以换行结尾
- **THEN** 刷新后所有新增行按写入顺序可读，无漏行或重复行
- **AND** 行索引的读取范围不包含已确认完整的历史行

#### Scenario: 补全未换行的末行

- **WHEN** 原文件末行没有换行符，写入方先补充该行文本，再写换行及下一行
- **THEN** 原末行保留原行号并显示拼接后的文本，新一行使用下一物理行号
- **AND** 仅补充原末行而没有产生新行的刷新，仍更新文本，但新增行数为零

### Requirement: 不可增量更新时安全恢复

系统 SHALL 区分追加、截断、替换／轮转和暂时不可访问。无法确认可以安全追加时，系统 SHALL NOT 将新字节接到旧索引上；文件可读后 SHALL 自动恢复更新。

#### Scenario: 原文件截断

- **WHEN** 已监视文件被截短或清空
- **THEN** 界面以“文件已截断”或等效文字提示变化，并在重建完成后仅显示现存内容和正确行数
- **AND** 截断不会被计为新增行

#### Scenario: 同路径轮转

- **WHEN** 当前路径被不同文件替换，即使新文件不比原文件小
- **THEN** 界面提示替换或轮转，完成刷新后只显示新文件的内容
- **AND** 新文件的行数不会被计为旧文件的新增行

#### Scenario: 文件暂时不可访问

- **WHEN** 监视中的文件暂时不存在或无法读取
- **THEN** 界面明确提示暂时无法更新，仍可用的旧内容标识为上次刷新结果，且不显示虚假的新增行数
- **AND** 文件恢复可读后自动刷新，无需用户关闭并重新打开

### Requirement: 刷新状态清晰且不中断阅读

系统 SHALL 以文字区分更新中、已更新和暂时无法更新，在刷新期间保留仍可用的已有视图，不用整页加载遮罩替代它。跟随状态与新增提示 SHALL 不只依赖颜色表达。

#### Scenario: 刷新期间继续查看

- **WHEN** 已打开日志正在刷新且上一次可读结果仍可安全展示
- **THEN** 用户仍可在已有结果中滚动和选择文本，刷新状态非阻塞地显示
- **AND** 刷新完成后，行内容与行数切换为同一次更新的结果

### Requirement: 跟随模式尊重阅读位置

系统 SHALL 提供可用键盘操作的自动跟随开关。追加时仅当跟随开启且用户在更新生效前仍位于当前视图底部，才自动滚至最新可见行；否则 SHALL 保留当前阅读位置。操作 SHALL NOT 抢占键盘焦点。

#### Scenario: 在底部跟随

- **WHEN** 自动跟随已开启，用户停在当前视图底部且刷新产生新的可见行
- **THEN** 最后一条可见行自动进入视口底部，键盘焦点保持不变

#### Scenario: 刷新期间离开底部

- **WHEN** 追加刷新开始时用户位于底部，但刷新生效前已向上滚动或主动跳转到历史位置
- **THEN** 刷新不把用户拉回底部，面板显示有新增内容

#### Scenario: 关闭跟随后停在底部

- **WHEN** 自动跟随已关闭，用户停在刷新前的底部，文件又追加了可见行
- **THEN** 视图不会自动滚动，并显示新增提示

### Requirement: 新增提示支持一次性回到末尾

系统 SHALL 在未自动跟随时提供非阻塞的新增提示，区分新增物理行数与无新增行的末行文本更新。回到末尾操作 SHALL 可通过键盘触发，定位到当前过滤条件下的最后可见行，并且不修改跟随开关。

#### Scenario: 多轮追加后查看新增

- **WHEN** 浏览历史期间两轮刷新分别新增两行与三行，且用户尚未回到当前视图底部
- **THEN** 界面显示累计新增五行
- **AND** 用户触发回到末尾后定位到最后可见行，清除该提示且保持原跟随开关状态

#### Scenario: 新增内容全部被过滤

- **WHEN** 追加的物理行均不符合当前搜索或图层过滤条件
- **THEN** 界面不把新增物理行数标为新增可见行数，也不跳到隐藏行
- **AND** 当前视图没有可见行时不提供无法执行的末尾跳转

### Requirement: 刷新保持当前分析条件一致

系统 SHALL 保留面板当前的图层与搜索配置，并使可见行、匹配计数和导航目标反映同一版本内容。追加 SHALL 保留未受影响行的书签；截断和轮转后 SHALL NOT 将已失效的书签静默标在不同内容上。

#### Scenario: 打开搜索过滤时追加

- **WHEN** 当前搜索处于过滤模式且有图层过滤，文件追加符合两种条件的行和只符合一种条件的行
- **THEN** 刷新后仅同时符合两种条件的新增行进入视图、匹配计数和匹配导航
- **AND** 未受追加影响且仍可见的书签继续指向原物理行

#### Scenario: 轮转后相同行号出现不同内容

- **WHEN** 文件轮转后，新文件在原书签的行号出现不同内容
- **THEN** 该行不被静默标记为原书签，原书签也不导航到该行

### Requirement: 忽略已过期的刷新结果

系统 SHALL 将刷新结果和提示限定在其所属文件与面板。较早文件版本或过期搜索配置的异步结果 SHALL NOT 覆盖较新的有效结果，已关闭的面板 SHALL NOT 因迟到的结果恢复或移动焦点。

#### Scenario: 更新期间切换或关闭面板

- **WHEN** 面板 A 正在刷新，用户切换至面板 B 或关闭 A，随后 A 的结果才返回
- **THEN** 该结果不改变 B 的行数、搜索结果、提示、焦点或滚动位置，已关闭的 A 不会重新打开

#### Scenario: 更新期间修改搜索条件

- **WHEN** 用户修改搜索词或图层，较旧配置的刷新结果在新配置结果之后返回
- **THEN** 页面继续显示按新配置计算的可见行、计数与导航结果

### Requirement: 追加前校验旧前缀指纹并在改写时按重写重建

文件监视判定为追加并尝试增量扩展前，宿主 MUST 校验旧文件前缀内容与上一版本记录的指纹一致（`SourceFile` 打开时记录：≤512KiB 全量 SHA-256；更大的文件取首尾 16KiB 与均匀 32 个 16KiB 采样窗口）。前缀不一致（例如同 inode 的 copytruncate/原地重写，即使新文件更大）MUST 拒绝增量扩展、按 `rewrite` 全量重建并重置新增行计数；正常纯追加 MUST 继续走增量索引。

#### Scenario: 同 inode 更大内容原地重写

- **WHEN** 已打开的大日志文件在同一 inode 上被截断并改写为更大且不同的内容后触发监视刷新
- **THEN** 刷新结果 `change` 为 `rewrite` 而不是 `append`
- **AND** 行数、行文本、可见结果与重新打开同一文件完全一致
- **AND** 新文件的行数不计为旧文件的新增行

#### Scenario: 正常追加仍增量扩展

- **WHEN** 文件仅在尾部追加新行且旧前缀内容未变
- **THEN** 前缀指纹校验通过并继续使用增量索引
- **AND** 刷新结果与全量重算一致

#### Scenario: 增量入口直接拒绝改写前缀

- **WHEN** 对已记录指纹的 `SourceFile` 执行 `open_incremental` 且新文件前缀指纹不一致
- **THEN** 返回 `CoreError::AppendConflict` 且不修改旧索引

### Requirement: 监视不可访问状态持久化并自动恢复

对普通文件监视调用 `CheckFileWatch` 且路径暂时不存在/不可读取时，宿主 MUST 把会话监视状态持久化为 `unavailable`，使随后 `GetFileInfo`、`FileSnapshot.watch`、诊断快照等读取到相同状态，且不丢失已有行内容；当文件恢复可读后，下一次成功检查或刷新 MUST 将状态恢复为 `ready` 并更新内容（即使恢复后的文件元数据与原基线相同）。状态更新 MUST 受文件实例/源版本栅栏保护，不覆盖已关闭或已切换版本的会话。

#### Scenario: 文件删除后快照保留 unavailable

- **WHEN** 已打开文件被删除后调用 `CheckFileWatch`
- **THEN** 响应状态为 `unavailable`
- **AND** 随后的 `GetFileInfo` 中 `watch.state` 仍为 `unavailable`

#### Scenario: 文件恢复后回到 ready

- **WHEN** 同一路径被重新创建并可读后再次调用 `CheckFileWatch`
- **THEN** 响应与 `GetFileInfo` 中 `watch.state` 恢复为 `ready`
- **AND** 行数/内容更新为恢复后的文件版本

### Requirement: 书签锚点重定位后操作按解析行命中同一存储书签

当书签锚点因文件头插入等编辑重定位到新物理行时，`GetBookmarks` 返回的 `line_index` 为解析后行号；对同一 `file_id` 调用 `UpdateBookmarkComment`/`ToggleBookmark` MUST 通过锚点解析映射到原存储键，更新其注释或删除该条书签，不得新增重复书签或静默丢失更新；最近书签导航 MUST 按解析后的物理行排序选择目标行。

#### Scenario: 重定位后更新注释与移除

- **WHEN** 文件 `alpha/needle line/omega` 第 1 行添加书签后，在文件头插入 `header` 行并刷新监视，书签返回 `lineIndex=2`
- **THEN** 对 `lineIndex=2` 调用 `UpdateBookmarkComment("note")` 返回仍为 1 条书签且 comment 为 `note`
- **AND** 对 `lineIndex=2` 调用 `ToggleBookmark` 后书签集合为空（不产生第二条）

### Requirement: 未变化快速路径必须校验文件身份

监视检查判断文件“未变化”前 MUST 同时满足大小、mtime 与文件身份（Unix dev/ino）均与基准一致；身份变化时即使大小与 mtime 相同 MUST 按 `replace` 重建源并发布新内容，不得继续返回旧 mmap 行内容或旧 `watch_change`。

#### Scenario: 同大小同 mtime 的轮转替换

- **WHEN** 已打开文件被替换为大小相同、mtime 与原文件相同但 inode 不同的新文件（内容不同）
- **THEN** `CheckFileWatch` 后读取的行内容为新文件内容，且 `watch.change == "replace"`
- **AND** 若大小/mtime/身份均未变化，快速路径仍返回 unchanged 且不重建源

### Requirement: 文件身份在所有受支持平台可用

文件监视基准/比较与非法日志转换快照 MUST 获取平台文件身份：Unix 使用 `dev/ino`，Windows MUST 使用稳定的文件创建时间（`creation_time`）映射到 `file_dev`（`file_ino` 可为 0）；只有目标平台不提供身份能力时才允许回退零值。Windows 上同路径替换必须能够基于身份变化被识别。

#### Scenario: Windows 文件身份非零

- **WHEN** 在 Windows 上对临时文件调用 `watch::read_meta` 或 `text_validation::file_identity`
- **THEN** 返回的 `dev`（创建时间）非零

#### Scenario: 监视基准与刷新身份一致

- **WHEN** Windows 上打开文件（`Session::open`）后调用 `CheckFileWatch` 读取同一文件
- **THEN** 会话 `file_dev` 与 `read_meta` 返回的创建时间一致，身份未变且大小/mtime 未变时走未变化快速路径

### Requirement: 监视状态变化事件与状态一致

文件监视状态（`ready`/`unavailable`）发生实际变化时，宿主 MUST 在响应前广播一条携带新状态的 `FileWatchUpdated` 事件，事件中的 `file_id`、`session_id`、`revision` 与 `sequence` 必须反映变更后的会话状态；状态未变化（重复的不可访问检查、已 `ready` 的快速路径检查、过期快照检查） MUST NOT 广播重复事件，只返回当前状态。经由未变化快速路径从 `unavailable` 恢复为 `ready` 同样属于状态变化，MUST 广播事件。

#### Scenario: 连续不可访问只广播一次

- **WHEN** 已打开文件被移走后连续调用两次 `CheckFileWatch`
- **THEN** 首次调用广播一条 `state=unavailable` 的 `FileWatchUpdated`
- **AND** 第二次调用（状态未变）不再广播事件，仍返回 `unavailable`

#### Scenario: 元数据未变快速路径恢复广播事件

- **WHEN** 文件以原 inode/size/mtime 移回并可读后调用 `CheckFileWatch`
- **THEN** 响应与 `GetFileInfo` 显示 `state=ready`
- **AND** 广播恰好一条 `state=ready` 的 `FileWatchUpdated`，其 revision/sequence 大于此前 unavailable 事件

### Requirement: 非 UTF-8 源锚点按原始字节与上下文重定位

`AnchorRecord`/`ContentAnchor` MUST 保留引文与上下文的原始字节（协议可选十六进制字段，仅非合法 UTF-8 时持久化；旧锚点缺省回退对应文本字节）。`resolve_anchor` 重定位 MUST 按原始字节搜索引文并比较原始上下文字节，不得使用有损 UTF-8 文本替代；非 UTF-8 编码（GBK/GB18030/Big5/Shift_JIS/EUC/EUC-KR/UTF-16 等）日志在文件头插入等造成行号偏移后，书签锚点 MUST 重定位到原内容行而不是误判悬空；工作区持久化重载后 MUST 保持同样重定位能力。内容确实不匹配时仍 MUST 悬空。

#### Scenario: 非 UTF-8 重复引文按上下文重定位

- **WHEN** 原始字节流包含两行相同的非法 UTF-8 字节引文且上下文不同，书签锚定第二行，随后在文件头插入新行
- **THEN** `resolve_anchor` 返回 `Relocated` 且目标为第二行偏移（按原始上下文消歧）

#### Scenario: GBK 书签头部插入后重定位并跨重启持久化

- **WHEN** GBK 日志第 2 行添加书签，文件头插入一行 GBK 文本并触发 `CheckFileWatch`，随后重启宿主重新打开文件
- **THEN** `GetBookmarks` 返回 `lineIndex=2`、`anchor.dangling=false`
- **AND** 锚点包含原始字节十六进制字段且重启恢复后仍重定位到第 3 行（0-based 2）

### Requirement: 监视刷新期间发布 updating 状态

当 `CheckFileWatch` 判定文件已变化并启动实际刷新（截断/替换/追加/重写）时，宿主 MUST 在开始计算前将会话监视状态置为 `updating`、递增 `session.revision/sequence` 并广播携带该状态的 `FileWatchUpdated` 事件（`GetFileInfo`/诊断同步可见），不中断已有内容视图。刷新成功提交 MUST 发布 `ready`（revision/sequence 继续递增）；失败、取消或被栅栏拒绝（如视图任务推进 `job_seq` 或编码切换提交新源版本）时，若该任务仍为当前监视任务 MUST 恢复 `ready`、清理 `watch_cancel` 并广播，被新任务取代时不得覆盖新任务状态。监视转为 `unavailable` 或快速路径恢复 `ready` 时 MUST 递增 `watch_job_seq` 并取消/清理 `watch_cancel`，使旧源在途刷新失效，迟到提交不得把 `unavailable` 覆盖为 `ready` 或改写已有行内容。

#### Scenario: 追加刷新事件顺序

- **WHEN** 已打开文件追加内容后调用 `CheckFileWatch`
- **THEN** 响应前的事件流依次包含 `state=updating` 与 `state=ready` 的 `FileWatchUpdated`
- **AND** 两条事件的 revision/sequence 严格递增
- **AND** 响应与随后 `GetFileInfo` 显示 `state=ready` 及新行数

#### Scenario: 取消或失败不永久停留在 updating

- **WHEN** 监视刷新因 RPC 取消/IO 失败/视图栅栏拒绝未提交且未被新任务取代
- **THEN** 会话恢复 `state=ready`、清理 `watch_cancel` 并广播一次更新事件

#### Scenario: 不可访问后迟到刷新不得覆盖状态

- **WHEN** 监视刷新在途期间文件被删除并调用 `CheckFileWatch` 进入 `unavailable`
- **THEN** 在途监视任务被取消并失效
- **AND** 旧任务的迟到提交被拒绝，响应与 `GetFileInfo` 保持 `unavailable` 且源内容不被覆盖

### Requirement: 空行内容锚点按上下文重定位而非空切片哈希精确命中

空引文（空行）内容锚点 MUST NOT 仅凭 `content_hash` 相等就判定 `Exact`（任意空切片哈希恒等）：原偏移 MUST 同时满足前上下文后缀匹配与后上下文前缀匹配才可返回 `Exact`。不满足时必须按锚点保存的原始前/后上下文字节定位候选空行，唯一候选返回 `Relocated` 指向新的空行起始偏移（空范围），多个候选无法消歧或找不到时 MUST 返回 `Dangling`；空行被非空内容替换 MUST 返回 `Dangling`，不得静默标记其他行。

#### Scenario: 文件头插入后空行书签重定位

- **WHEN** 文件 `alpha\n\nomega\n` 的第 1 行（空行，字节 6..6）创建书签锚点，随后文件头插入 `header\n` 并刷新监视
- **THEN** `resolve_anchor` 返回 `Relocated { byte_start: 13, byte_end: 13 }`（新空行起始偏移）
- **AND** `GetBookmarks` 返回 `lineIndex=2` 且 `anchor.dangling=false`

#### Scenario: 空行被非空内容替换

- **WHEN** 原文件 `alpha\n\nomega\n` 的空行在重写后变为 `alpha\nX\nomega\n`
- **THEN** `resolve_anchor` 返回 `Dangling`，不得返回旧偏移 `Exact`

#### Scenario: 无变化或末尾追加保持 Exact

- **WHEN** 文件内容未变或仅在空行之后追加内容（空行偏移 6..6 不变且上下文仍匹配）
- **THEN** `resolve_anchor` 返回 `Exact { byte_start: 6, byte_end: 6 }`

### Requirement: 书签操作按锚点解析后的物理行寻址

`UpdateBookmarkComment` 与 `ToggleBookmark` MUST 以书签锚点解析后的物理行作为唯一寻址依据：`UpdateBookmarkComment` 仅更新解析后行号等于请求行号的书签；旧存储键行号若已被锚点重定位到其他物理行，对该旧行号的更新/注释操作 MUST NOT 作用到已重定位书签。对旧存储键行号（当前无书签的新内容行）调用 `ToggleBookmark` MUST 在该行新增书签并保留已重定位书签（先将其存储键/锚点迁移到解析后的物理行），MUST NOT 删除或覆盖已重定位书签；无法安全迁移（目标行已占用或无法解析）时 MUST 保持书签集合不变。

#### Scenario: 旧存储键行号更新注释不误改

- **WHEN** 第 1 行添加书签后文件头插入 `header`，书签解析到第 2 行；随后对第 1 行调用 `UpdateBookmarkComment("wrong")`
- **THEN** 书签仍为 1 条、`lineIndex=2`、注释保持原值（空字符串）

#### Scenario: 旧存储键行号切换与重定位书签共存

- **WHEN** 上述状态下对第 1 行调用 `ToggleBookmark`
- **THEN** 第 1 行新增一条书签，原第 2 行书签保留，`GetBookmarks` 返回两条（`lineIndex=1` 与 `lineIndex=2`，注释均为空）
- **AND** 再次对第 1 行调用 `ToggleBookmark` 只移除第 1 行书签，第 2 行书签仍保留

### Requirement: 监视未变化快速路径校验 ctime 检测同 mtime 原地改写

`CheckFileWatch` 未变化快速路径与前缀/刷新栅栏 MUST 在 `size`、`mtime`、文件身份（dev/ino 或 Windows creation_time）之外同时比较文件状态变更时间 `ctime`（Unix 纳秒）；监视处于 `ready` 时任一字段不同 MUST NOT 返回 `unchanged` 缓存内容，必须进入刷新流程。文件从 `unavailable` 恢复且 size/mtime/身份与原基线一致时，MAY 仅在共享内容采样指纹仍与快照一致时沿用快速恢复路径返回 `ready` 并同步新的 `ctime` 基线（避免 rename 改 ctime 触发无谓重建）；内容指纹不一致 MUST NOT 走快速恢复，必须进入刷新流程并反映新内容。下一次正常监视的 ctime 变化仍须刷新。同 inode 原地改写为不同内容且保持相同大小、恢复相同 mtime 时，`ctime` 变化 MUST 被判定为 `rewrite` 并重建源/计划，使读取内容反映新字节；追加/截断/替换及元数据完全未变文件的既有行为保持不变。

#### Scenario: 同大小同 mtime 原地改写

- **WHEN** 打开 `alpha\n`（6 字节）并建立监视基线后，同 inode 原地改写为同大小 `bravo\n` 且恢复原 mtime
- **THEN** `CheckFileWatch` 完成刷新后 `change` 为 `rewrite`
- **AND** 读取内容为 `bravo`

#### Scenario: 元数据完全未变

- **WHEN** 文件 size、mtime、ctime 与身份均未变化
- **THEN** 快速路径返回 `unchanged` 且不重建源/计划；`unavailable` 状态可恢复为 `ready`

#### Scenario: unavailable 期间同大小同 mtime 改写后恢复

- **WHEN** 文件不可访问进入 `unavailable` 后，同 inode 被改写为同大小不同内容并恢复原 mtime，再移回原路径
- **THEN** `CheckFileWatch` 不返回 `unchanged`/旧内容，而是按 `rewrite` 刷新源与计划并恢复 `ready`
- **AND** 后续读取返回改写后的新内容

### Requirement: 小文件同 inode 重写同样按 rewrite 归类

文件监视对任意大小文件（含小于增量阈值的文件）判定为追加前，MUST 使用与增量路径共用的旧前缀内容指纹校验确认旧前缀未被改写；前缀不一致（例如同 inode 截断后重写为更大内容）MUST 归类为 `rewrite`，提交后重置累计新增行数（`appendedTotal=0`）并递增 `watch_generation`，不得报告为 `append` 或累计虚假新增行；前缀一致的正常追加保持 `append` 语义不变。

#### Scenario: 小文件同 inode 更大内容重写

- **WHEN** 已打开的 `<64KiB` 日志文件在同一 inode 上被截断并重写为更大的不同内容后触发监视刷新
- **THEN** 刷新结果 `change` 为 `rewrite` 而不是 `append`
- **AND** `CheckFileWatch` 返回的 `FileWatchStatus.change` 为 `rewrite` 且 `appendedTotal` 为 0
- **AND** 行数与行文本与新文件一致，不累计旧文件重写产生的虚假新增行数

#### Scenario: 小文件正常追加仍为追加

- **WHEN** 小文件仅尾部追加新行且旧前缀内容未变
- **THEN** 刷新结果 `change` 保持 `append`
- **AND** 新增行计数与追加行数一致

### Requirement: 书签行锚点遵循统一行内容语义并跨换行符归一化重定位

书签行锚点的创建 MUST 使用与显示/搜索/导出统一的物理行内容字节（CRLF 行不得包含行尾 `\r`，UTF-16 按码元裁剪），核心与宿主 MUST 共用同一创建实现。锚点解析 MUST 在仅换行符表示变化（CRLF⇄LF，包括 UTF-16 LE/BE）时按逻辑内容与归一化上下文重定位到原内容行，不得误判 `Dangling`：重复行 MUST 以归一化上下文消歧，空行锚点 MUST 可跨 EOL 归一化重定位；旧版已持久化且引文含尾 `\r` 的锚点 MUST 同样可重定位。内容确实不匹配或上下文歧义时仍 MUST 返回 `Dangling`。

#### Scenario: CRLF 行锚点引文不含 CR 且头部插入后重定位

- **WHEN** 文件 `alpha\r\nneedle line\r\nomega\r\n` 第 1 行创建书签锚点，随后文件头插入 `header\r\n`
- **THEN** 锚点引文为 `needle line` 且哈希等于 `needle line`，字节范围不包含行尾 `\r`
- **AND** `resolve_anchor` 在头部插入后返回 `Relocated` 指向新行内容范围，`GetBookmarks` 返回 `lineIndex=2` 且 `anchor.dangling=false`

#### Scenario: CRLF 与 LF 归一化后书签仍重定位

- **WHEN** 打开 CRLF 文件为 `needle line` 行添加书签，文件整体归一化为 LF（或反向 LF→CRLF）并包含头部插入后触发 `CheckFileWatch`
- **THEN** `GetBookmarks` 仍返回重定位后的行号且 `anchor.dangling=false`，引文为 `needle line`
- **AND** 重复行的上下文消歧与空行锚点在同一归一化下仍返回 `Relocated`，旧版引文含尾 `\r` 的锚点亦同

#### Scenario: 内容真实变化仍悬空

- **WHEN** 文件内容被替换为不含原引文的文本
- **THEN** `resolve_anchor` 返回 `Dangling`，不得因 EOL 容错误匹配其他内容
