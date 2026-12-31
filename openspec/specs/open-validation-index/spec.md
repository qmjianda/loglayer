# open-validation-index Specification

## Purpose
TBD - created by archiving change optimize-open-validation-index. Update Purpose after archive.
## Requirements
### Requirement: 合法 UTF-8/ASCII 打开路径单趟校验与索引且结果逐字段等价

打开本地文件（含 `.gz` 解压后的受管文件）在需要“严格校验后立即建立稀疏索引”的路径（`Session::open_with_progress`，覆盖 RPC `OpenFile` 与 CLI `Ready`；以及 `SetFileEncoding` 后台校验重开）MUST 复用同一份只读 mmap 与同一套既有严格扫描逻辑，对合法 UTF-8/ASCII 文件在同一趟全文件字节扫描中同时完成严格校验与 `LineIndex` 稀疏检查点构建，并返回与旧 `validate_log_file[_with_progress] + SourceFile::open` 逐字段一致的结果。旧公开入口 `validate_log_file[_with_progress]`、`SourceFile::open`、`LineIndex::build`、`inspect_log_file` 的行为与语义 MUST 保持不变。

#### Scenario: 合法 UTF-8/ASCII 各边界结果逐字段一致

- **WHEN** 对覆盖以下样本分别调用新单趟打开路径与旧 `validate_log_file + SourceFile::open` 打开路径：纯 ASCII LF、ASCII CRLF、UTF-8 BOM、空文件、仅 UTF-8 BOM、末尾无换行、超长单行（跨越多个 1MiB 检查点阈值）、以及包含多字节字符的合法非 ASCII UTF-8
- **THEN** 两条路径返回的 `TextInspection` 逐字段相等：`schema_version`、`status`、`encoding`、`encoding_label`、`requested_encoding`（含 `auto`/显式别名规范化标签）、`encoding_source`（包括 `utf-8`/`bom`/`fallback`/`user`/`detected`）、`invalid_bytes`、`nul_count`、`max_invalid_span`、`samples`、`convertible`、`policies`、`candidate_encodings`、`recommended_encoding`、`alternate_encodings`、`policy_id`、`preview`、`preview_truncated`、`snapshot`（快速合法路径均为 `None`）、`reason`
- **AND** 两条路径返回的 `SourceFile` 字段逐项一致：`path`、`source_path`、`compressed`、`size`、`encoding`、`encoding_label`、`encoding_source`、`line_count`、`generation`、`content_fingerprint`、`cutoff_bytes` 语义、`data()`/`sample()` 字节内容与 `latest_timestamp` 初始状态
- **AND** 单趟返回的稀疏行目录与 `LineIndex::build(data, encoding)` 逐项相等：`checkpoints` 长度与每个 `(offset, line)`、`line_count`、`bom_len`、`line_break`、`size`、`next_checkpoint` 全部相同

#### Scenario: 路径与字段等价（relative / symlink / gzip 派生路径）

- **WHEN** 分别通过相对路径（如 `./name.log` 或含 `..` 的路径）、Unix 符号链接路径、gzip 解压产生的 `.loglayer/decompressed/<...>` 派生路径，以及普通绝对路径打开合法样本
- **THEN** 单趟入口用与 `inspect_internal` 一致的 canonical 路径执行 `File::open`/mmap 并写入 `TextInspection.snapshot.path`（完整检查时；快速合法 `snapshot=None`），同时 `SourceFile.path` 精确保留调用方传入的原 `read_path`（gzip 派生路径/相对路径/符号链接原值）、`SourceFile.source_path` 精确保留原 `source_path`（gzip 为原始 `.gz`）、`compressed`/`size`/`encoding`/`encoding_label`/`encoding_source`/`line_count`/`generation`/`content_fingerprint`/`latest_timestamp`/`cutoff_bytes` 与旧路径逐项相等
- **AND** `Session::open_with_progress` 后续的 `cleanup_read_path` 仍以局部 `read_path` 执行 gzip 派生文件/空 `decompressed`/新建空 `.loglayer` 回滚；`host::cleanup_failed_open` 仍能通过 `session.source.path` 的 `decompressed` 组件识别并删除派生文件，行为不变

#### Scenario: 编码解析、别名与 BOM/替代编码矩阵一致

- **WHEN** 覆盖 `requested_encoding` 为 `None`、`Some("")`、`Some("auto")`、显式别名（`"UTF8"`/`"utf_8"`/`"cp936"`/`"utf16"` 等）、显式不匹配编码（GBK 文件传 `"utf-8"`）、不支持编码，以及样本为纯 ASCII、UTF-8 BOM、UTF-16 LE/BE BOM、GBK、Windows-1252、非法 UTF-8 但自动检测到合法替代编码（`status="valid"`、`encoding_source="detected"`、`reason="alternate_encoding_valid"`）
- **THEN** 单趟入口采用与 `inspect_internal` 相同的 `canonical_requested` 规则（`None|""|"auto" -> None`，其它 `normalize_encoding`，失败错误携带原始值字符串）、64KiB 样本与 `detect_encoding`；`requested_encoding` 标签、主编码、`encoding_source`、`encoding_label` 与旧路径逐字段一致
- **AND** 显式编码时 `encoding_source="user"`；自动检测 UTF-8 BOM 为 `"bom"`、空文件为 `"fallback"`、纯 ASCII/UTF-8 为 `"utf-8"`；旧 `SourceFile::open(Some(inspection.encoding))` 内部的 `"user"` 来源仍按旧流程被 `inspection.encoding_source` 覆盖；替代编码 valid 路径回退旧 `SourceFile::open` 并使用替代编码与 `detected` 来源

#### Scenario: 检查点阈值边界与行切分语义精确一致

- **WHEN** 构造以下样本：换行位置恰在 `bom_len + k * 1MiB` 阈值、阈值前后 ±1 字节、同一 16B SSE2 向量内多个换行且其中某个跨阈值、检查点阈值恰在 EOF、文件末尾恰为换行、末尾无换行、BOM 后首行为空行、CRLF（`\r\n` 只在 `\n` 后建检查点）、超长行跨多个阈值
- **THEN** 单趟观察者产出的 `checkpoints` 与 `LineIndex::build` 逐项完全一致：SSE2 向量内跨阈值换行的检查点行号等于“向量前累计行数 + 该换行在 `nl_mask` 中低位的置位数 + 1”，`next_checkpoint` 按 `while next >= next_cp { next_cp += 1MiB }` 追平，不产生重复/缺失/偏移错位检查点
- **AND** 空文件与仅 BOM 文件均得到 0 行、0 检查点，`bom_len` 与 `next_checkpoint`（`bom_len + 1MiB`）与旧 `LineIndex::build` 相同；末尾非换行补 1 行、EOF 换行不补尾行且不建 EOF 检查点

#### Scenario: 非 ASCII UTF-8 慢路径与跨块边界检查点一致

- **WHEN** 构造包含多字节 UTF-8 字符（如 3 字节 CJK）跨 1MiB `StreamScanner` 块边界、块边界前后紧邻换行、BOM 后多字节、CRLF 与多字节混排、以及预览超过 4096 字符（UTF-8 字节长度 >4096）的合法样本
- **THEN** 慢路径观察者使用 `processor.offset_base`/pending 合并后的原始绝对字节偏移记录换行位置，产出的全部 `LineIndex` 字段/检查点与 `LineIndex::build` 逐项相等；`preview` 仍按 4096 Unicode 标量截断、`preview_truncated` 与字节长度无关并与旧 `inspect_log_file`/`validate_log_file` 相同
- **AND** 若实现按 Q4 降级为仅 ASCII 单趟，则非 ASCII UTF-8 样本经旧双趟回退仍满足逐字段/逐检查点一致，且不得声称其走单趟观察者

#### Scenario: 非 UTF-8 与多字节编码逐字段一致

- **WHEN** 对 GBK、UTF-16 LE（含 BOM）、UTF-16 BE（含 BOM）、Windows-1252、Shift_JIS/Big5 等非 UTF-8 编码样本，以及 UTF-8 主编码但被检测/显式指定为其它编码的样本分别执行新打开路径与旧 `validate_log_file + SourceFile::open`（含 `auto` 与显式编码参数、含相对/符号链接/gzip 派生路径）
- **THEN** 两条路径的 `TextInspection` 全部字段与 `SourceFile` 全部字段（含路径原值、编码、标签、`encoding_source`、行数、检查点语义、内容采样指纹、预览）逐项一致
- **AND** 非 UTF-8 主编码样本在发出任何新进度回调/任何前置扫描前直接委托既有实现，不产生额外的整文件预扫描或错误索引

### Requirement: 非法/二进制/编码不匹配、错误映射与清理逐字段保持

新打开路径在不能确认合法 UTF-8 单趟结果时 MUST 回退既有校验/完整检查逻辑，不得改变错误分类、检查字段、哈希快照、候选编码、样本、错误变体或 RPC 错误映射；任何成功条件不满足时 MUST 丢弃未完成索引，不返回部分 `SourceFile`。

#### Scenario: 非法 UTF-8/NUL/二进制/编码不匹配分类与字段一致

- **WHEN** 对包含非法 UTF-8 字节序列、混合 NUL 与合法/非法字节、纯 NUL、二进制签名（如 ELF/PNG/`GIF87a`/`%PDF-` 等含纯 ASCII 签名者）、高控制字符比例二进制内容、以及显式选择错误编码导致 `encoding_mismatch` 的样本调用新路径与旧 `validate_log_file`/`validate_log_file_with_progress`
- **THEN** 两者的 `status`（`invalid_text`/`binary`/`encoding_mismatch` 或自动检测下合法替代编码的 `valid`）、`reason`、`convertible`、`policy_id`、`policies`、`candidate_encodings`、`recommended_encoding`、`alternate_encodings`、`invalid_bytes`、`nul_count`、`max_invalid_span`、`samples`（每条 `byte_offset`/`line`/`kind`/`length` 与顺序）、`preview`、`preview_truncated`、`snapshot`（完整检查必须含相同 canonical path/device/inode/size/mtime/cutoff/sha256）逐字段相等
- **AND** 打开调用对非 `valid` 结果返回的错误类型与旧路径一致（`CoreError::InvalidLog` 携带相同 inspection；IO/不支持编码/取消的映射不变），且不提交/不建立会话或索引

#### Scenario: 错误流、错误优先级与 RPC 载荷逐项一致

- **WHEN** 分别传入不存在的路径、目录/不可读路径、显式不受支持编码名（含原始字符串消息）、空字符串/`auto`/编码别名、空文件、非法/二进制/编码不匹配文件，以及在打开/编码切换过程中取消
- **THEN** 新入口按固定映射返回 `CoreError`：`ValidationError::Io/Cancelled/UnsupportedEncoding` → `CoreError::Io/Cancelled/InvalidEncoding(原字符串)`，非 `valid` inspection → `CoreError::InvalidLog(Box<TextInspection>)`，回退 `SourceFile::open` 失败原样返回；错误优先级与旧 `inspect_internal` 一致（canonicalize → 编码规范化 → 打开/mmap → 扫描），空/`auto` 归一化为自动检测；`Session::open_with_progress` 既有 `!resolved.is_file()` 预检（`CoreError::InvalidData("file not found: ...")` → RPC `InvalidInput`）在调用新入口前保持原样，直接核心入口/`SetFileEncoding` 才进入 canonicalize IO 映射
- **AND** 宿主 `map_core_error`/`invalid_log_rpc_error` 产出的 RPC `code`（`InvalidTextFile`/`BinaryFile`/`EncodingMismatch`/`InvalidInput`/`NotFound`/`Cancelled`/`Internal`）、`message`、`request_id` 与 `context`（`fileId`、`code`、`status`）及 `context.inspection` DTO 与旧路径逐项一致；`Session::open_with_progress` 的 `cleanup_read_path` 与 `SetFileEncoding` 的 `settle_aborted_encoding_job` 在对应错误分支的清理/回滚副作用一致
- **AND** 核心与宿主各有单测验证合法/非法/二进制/编码不匹配/IO/不支持编码/取消的错误变体与副作用；核心 `open_validated` 取消（预取消与中途确定性取消）返回 `Cancelled`、不返回部分源/索引且不写盘；`inspect_log_file` 取消仍返回 `ValidationError::Cancelled`

### Requirement: 进度回调序列、取消与只读检查语义保持

进度回调 MUST 与旧 `validate_log_file_with_progress` 对同一 fixture 产生**逐项相同的回调序列与调用次数**（不仅是单调/终点相同）：快速合法扫描按 `p*85/100` 映射并显式到 85；非合法完整检查按 `85+p*10/100` 映射并显式到 95；`Session::open_with_progress` 在 validate 返回并完成源构造后补 100（旧流程 85/95 均在 validate 内报告）。`inspect_log_file`/`inspect_text_file` MUST 保持只读、不构建行索引、不产生写副作用；取消 MUST 返回取消错误且不产出部分结果或残留索引/文件。

#### Scenario: 合法/边界/慢路径原始进度序列逐项相等

- **WHEN** 对同一 fixture 分别捕获旧 `validate_log_file_with_progress(path, encoding, Some(cb))` 与新单趟入口（及 `Session::open_with_progress` 包装）的原始 `Vec<u32>` 回调序列：空文件、仅 UTF-8 BOM、小于 1MiB、恰好 1MiB、1MiB±1、多块且尾块不足 1MiB、ASCII CRLF、合法非 ASCII UTF-8（含跨块多字节）
- **THEN** 新旧原始序列逐项相等（含重复值，例如仅 BOM/单块合法为 `[0,85,85]`、空文件为 `[0,85]`；Session 成功后再追加 `100`），调用次数一致且全部 ≤100
- **AND** 覆盖 `Session::open_with_progress` 旧流程事实：合法 quick 在 validate 内报告到 85（随后 Session 报 100）；非合法完整检查在 validate 内报告到 95（不继续打开）；新入口不改变这些阶段端点

#### Scenario: 快速失败/非 UTF-8 回退进度序列逐项相等且不重复 quick 扫描

- **WHEN** 对显式 `utf-8` 的非法文件（quick 非 valid → full 检查）、auto 检测到合法替代编码的文件（quick valid alternate，不进入 full）、二进制文件、编码不匹配文件，以及 GBK/UTF-16/Windows-1252 非 UTF-8 文件分别捕获旧/新原始进度回调序列
- **THEN** 新旧原始序列逐项相等（含 quick 末尾 85、full 起始 85 与末尾 95 的重复值/次数），UTF-8 快速失败复用 quick `ScanOutcome` 不产生额外 quick 扫描，非 UTF-8 在发出任何新回调前直接委托旧路径；`fast-path` 未进入时索引/观察者不产生部分结果
- **AND** 对不支持编码/缺失路径等错误在发出回调前失败的行为与旧路径一致；若复用 quick outcome 导致任何 `TextInspection`/`snapshot` 字段差异，则回退旧 validate 完整流程并保持逐字段等价（性能让位于正确性）

#### Scenario: 取消在检查点生效且不产出部分索引或副作用

- **WHEN** 通过确定性取消回调在扫描开始、块边界或固定间隔检查点触发取消，分别调用 `inspect_log_file`（携带 cancel）与 `SourceFile::open_validated`（传入 cancel，覆盖 progress=None 与 progress=Some 的新增组合），并覆盖 gzip 解压后文件取消场景
- **THEN** `inspect_log_file` 返回 `ValidationError::Cancelled`，不返回检查结果、不计算/保留快照、不写任何文件；`open_validated` 返回 `CoreError::Cancelled`，不返回 `ValidatedSource`/部分 `SourceFile`/索引，取消后不再调用 progress 回调
- **AND** 宿主 `Session::open_with_progress` 与 `SetFileEncoding` 现有路径仍传 `cancel=None`（由既有 pending-open/job 取消与 `cleanup_failed_open`/`settle_aborted_encoding_job` 处理），取消/失败后解压缓存与工作区副作用按清理规则处理，与旧路径一致

#### Scenario: 只读 inspect 不额外建立索引且旧调用零开销

- **WHEN** 对合法大 ASCII 文件调用 `inspect_log_file`、经宿主调用 `inspect_text_file`、执行 `convert_log_file_snapshot`/strings 提取，以及调用新单趟打开路径
- **THEN** 通过仅测试编译的观察者/索引激活计数（线程隔离避免并行测试串扰）与代码路径断言：`inspect_log_file`/`inspect_text_file`/转换/strings 期间计数为 0（不分配/不构建 `LineIndex`、无写副作用），新单趟打开合法 UTF-8 时计数 >0；`inspect_log_file` 返回值（含 `snapshot`、`preview`、全部字段）与改造前逐字段一致
- **AND** 既有扫描/转换调用方使用 `Noop` 单态化路径，不承担观察者分支或额外索引内存开销

### Requirement: 清理、工作区副作用与既有调用点语义不变

接入单趟路径 MUST 保持 gzip 解压失败清理、工作区无副作用、`SetFileEncoding` 提交/回滚、watch 全量/增量刷新、编码重建及基础源/索引 API 的全部既有语义。只允许 `Session::open_with_progress` 与 `SetFileEncoding` 的校验+打开段使用新路径，其它调用点保持原实现。

#### Scenario: gzip 解压成功/失败清理与工作区副作用一致

- **WHEN** 打开合法 gzip 日志，以及打开“解压成功但校验为非法/编码不匹配/二进制或校验阶段 IO 失败/取消”的 gzip 日志（分别在新路径与旧路径）
- **THEN** 合法 gzip 仍按既有流程保留解压缓存并打开派生源，`compressed=true`、`source_path` 指向原始 `.gz`、`SourceFile.path` 为 `.loglayer/decompressed/...` 原路径；失败/取消时与旧路径一样删除受管解压文件与新建的空父目录/空 `.loglayer` 目录（仅当打开前不存在），不留下残留文件
- **AND** 普通（非 gzip）文件校验失败或取消时不创建/修改 `.loglayer` 文件、不改变既有工作区文档、不写入任何持久化键；成功打开的后续书签/JSON 检测/会话提交时序不变

#### Scenario: SetFileEncoding 保持校验/重建/回滚语义

- **WHEN** 在已有打开会话上通过 `set_file_encoding` 切换到合法编码、切到非法/不支持编码、以及切换过程中触发取消/并发提交
- **THEN** 新路径产出的 `SourceFile`（含 `path` 原值、`source_path`、编码、`encoding_source`、行数、检查点语义、内容指纹字段）与旧 `validate_log_file + SourceFile::open` 逐项一致，`compute_plan` 结果与旧路径逐字段一致；失败时旧会话状态、`job_seq`/`generation` 栅栏与错误响应保持既有行为，旧会话不被替换、不产生事件泄漏
- **AND** `SetFileEncoding` 仍仅使用请求取消令牌控制 `compute_plan`/提交栅栏；验证阶段传 `cancel=None` 与既有语义一致；失败走 `settle_aborted_encoding_job` + `map_core_error`

#### Scenario: watch、增量与基础 API 保持原路径

- **WHEN** 对打开文件触发 watch 追加/重写/截断/替换刷新、`SourceFile::open_incremental`、`cutoff_view`、`from_memory`/`from_provider`、`reindex_with_encoding`、`LineIndex::build`/`extend` 以及 CLI 启动预检 `validate_log_file`
- **THEN** 这些路径继续使用原有的 `SourceFile::open`/`LineIndex::build`/`LineIndex::extend`/`validate_log_file` 语义：watch 全量重开不新增校验步骤、append 仅扫描新字节、rewrite/truncate 判定与行数、书签/锚点与计划结果与改造前一致；`LineIndex::extend` 逻辑不变且现有 build/extend/open_incremental 单测全绿
- **AND** `cli` 预检仍为只读 `validate_log_file` 且错误退出码/提示不变；读模式/权限等访问控制行为不受影响；未修改 `access.rs`/`rpc.rs`/其它既有 OpenSpec 变更与第 1/2 轮未提交改动

### Requirement: 性能目标与回归口径

合法 UTF-8/ASCII 打开路径 MUST 只对文件字节做一趟完整扫描（校验与稀疏索引合并），相对旧 `validate_log_file + SourceFile::open` 双趟有明确收益；小文件、非 UTF-8 回退路径、非法/二进制路径与只读 inspect 不得显著退化。验证 MUST 以可重现基准/扫描计数观测，不使用脆弱绝对耗时单测。

#### Scenario: 1.3GB ASCII 显著减少一次全扫描且达到性能目标

- **WHEN** 在固定环境（WSL2 Linux ext4、release 构建、`/tmp/opencode/large_test.log` 约 1.3GB / 22,919,353 行 ASCII CRLF，注明页缓存冷/热状态，默认 1 次预热后至少 3 次测量取中位数并记录原始值）分别运行旧 `validate_log_file + SourceFile::open` 与新单趟打开路径，并用确定性扫描计数/测试钩子或结构审查确认完整文件字节扫描次数
- **THEN** 新路径对合法 UTF-8/ASCII 文件执行 1 次完整文件字节扫描（旧路径 2 次），返回与旧路径逐字段一致的结果（行数 22,919,353、检查点 1,251、指纹相同）
- **AND** 同轮同机中位数耗时相对旧路径（约 427–452ms 基线）下降至少 25%（按单趟原型约 275–295ms 扫描 + 固定成本估计约 282–302ms，目标保守取 ≤约 320ms 或同轮旧基线×0.75，同时不超过 `单趟原型扫描 + 指纹 + 10% 噪声`），环境/命令/冷热状态/原始数字记录到 `docs/BENCHMARKS.md` 新章节；不以硬编码绝对毫秒数作为单元测试断言

#### Scenario: 小文件与回退路径无显著退化且无额外 quick 扫描

- **WHEN** 同轮同机以预热 + 多轮中位数（记录原始值）测量 256KB/4MB ASCII 小文件、8MB UTF-8 CJK、GBK、UTF-16 LE/BE、Windows-1252、非法 UTF-8（auto 替代 valid 与显式 `utf-8` 非法两类，后者验证总扫描次数与旧路径相同）、非法+NUL、二进制及只读 `inspect_log_file`
- **THEN** 合法 ASCII 小文件与合法 UTF-8 路径结果一致且中位数不显著退化（同轮旧路径对比允许 ≤10% 噪声，预期持平或略优）；非 UTF-8/非法/二进制回退路径与旧路径同量级（≤10% 噪声内，无额外整文件预扫描、无第三次扫描）；`inspect_log_file` 行为与耗时同量级不变
- **AND** 基准验证报告包含原始数字、fixture 生成方式与命令，临时 benchmark/脚本/大文件在实现收尾前清理且不提交；单测只断言确定性结果、扫描/观察者计数与内存/索引结构约束（不写耗时阈值）；回退路径若复用 quick outcome 导致字段/快照差异则优先保证逐字段一致而非性能

