# latest-timestamp-scan Specification

## Purpose
TBD - created by archiving change optimize-latest-timestamp-scan. Update Purpose after archive.
## Requirements
### Requirement: `latest_timestamp` 并行扫描与串行语义逐字段等价

`SourceFile::latest_timestamp()` 在冷缓存首次计算时 MUST 按源的行块（`chunk_ranges_from(0)`）并行扫描并与旧单线程顺序扫描返回完全相同的 `Option<NaiveDateTime>`（`None` 与 `Some` 的时间值逐字段一致）。并行扫描 MUST 复用 `SourceFile` 的既有行切分（`chunk_iter`/`RawLineIter`）、去行尾 CR 解码（`decode_cow`）与 `parse_time_for_filter(content, "auto")` 语义，MUST NOT 改变时间格式优先级、时区/字段解析规则或回退行为。结果 MUST 不依赖线程数、块调度顺序或机器核数。每块只保留最大时间戳归并，MUST NOT 缓存全文件匹配行/字符串列表或新增每行分配。

#### Scenario: 1.3GB 级稀疏/密集/缺失混合与块边界等价

- **WHEN** 对同一源（覆盖 1.3GB 级大文件或等价合成大文件：时间戳稀疏分布、密集分布、完全缺失时间戳、含空行/超长行）分别以单线程基线与并行 worker 上限 >1 计算 `latest_timestamp()`，且时间戳跨越多个约 1MiB 稀疏检查点块与块边界（时间戳位于块首/块尾/跨块行）
- **THEN** 并行实现与单线程基线返回完全相同的 `Option<NaiveDateTime>`
- **AND** 最大时间戳出自正确行（不是因块切分丢失/重复某行或误用块边界字节）

#### Scenario: 多编码、换行与 BOM 边界等价

- **WHEN** 使用 UTF-8、GBK、UTF-16 LE/BE（含 BOM 与 BOM 长于/等于/不足内容长度）源，行尾为 LF 或 CRLF，包含行首 BOM、行尾 CR、末尾无换行、空文件、仅 BOM、多字节字符与超长行
- **THEN** 并行与单线程 `latest_timestamp()` 结果完全一致，且与 `raw_lines()`/`decode_line` 的行语义不漂移（空文件/仅 BOM/`bom_len >= data.len()` 返回 `None`，不 panic）
- **AND** UTF-16 双字节换行与 GBK 行尾 CR 去除后的时间戳解析结果一致；超长行跨 1MiB 但未被块边界切开

#### Scenario: 多格式 auto 解析与格式模式语义不变

- **WHEN** 源行混合包含 ISO 8601（含 `T`/时区/小数秒）、标准空格日期时间（含逗号毫秒）、US 日期时间、time-only 与 Unix 秒/毫秒时间戳，或多种格式并存
- **THEN** 并行与单线程 `latest_timestamp()` 均按既有 `auto` 格式优先级返回相同最大时间戳（固定 `"auto"`，不引入新的时间格式配置）
- **AND** `parse_time_for_filter` 的 `iso`/`standard`/`unix`/`auto` 四种模式的既有解析实现、空白/数字前缀/匹配位置规则与解析结果保持不变（不重写或替换该函数）

#### Scenario: 空或无可解析时间戳源

- **WHEN** 源为空文件、仅 BOM、没有任何数字/时间戳行、或仅含超出 chrono 可表示范围/非法日期时间
- **THEN** 并行与单线程均返回 `None`（不发生 panic、不错误返回 `Some`）
- **AND** 增量追加后若新后缀出现有效时间戳则新版本返回正确最大值

### Requirement: `open_incremental` 精确后缀扫描与缓存语义逐行等价

`latest_timestamp()` MUST 维持 `OnceLock<Option<NaiveDateTime>>` 单次初始化缓存；`open_incremental` 的增量缓存语义 MUST 与旧实现逐行等价：仅当旧源 `latest_timestamp` 缓存已初始化时，新源才从精确 `start_line = touched_last_line ? old.line_count().saturating_sub(1) : old.line_count()` 扫描后缀 `[start_line, new.line_count)` 并与旧值取 max 后写入新缓存；若旧源缓存未初始化，新源 MUST 保持未初始化且不得提前扫描/填充。块内起点 `from_line` 必须在不改变行号、不触发 `< from_line` 行解码/解析的前提下处理（`chunk_ranges_from(from_line)` 首块可能 `line_start < from_line`）。

#### Scenario: 追加新行、补全无尾换行末行、空追加/仅换行

- **WHEN** 旧源已缓存最大时间戳，随后在同一文件追加：完整新行（以换行结束）、补全旧文件无尾换行的最后一行（`touched_last_line = true`，改写最后时间戳/行尾追加内容）、仅追加换行或空字节、追加后旧最大值被更新值取代/不被取代、追加更早时间戳
- **THEN** `open_incremental(...).latest_timestamp()` 与测试内串行参考 `serial_latest_timestamp_from(old_source, new_source, start_line)`（复刻旧 `RawLineIter::from_start/from_line` 顺序扫后缀并取 max）以及全量重扫 `new_source.raw_lines()` 的最大时间戳逐字段相等
- **AND** `touched_last_line` 为 true 时从 `old.line_count()-1` 起扫描（包含被补全/改写的最后一行及后续新行）；旧文件以换行结尾时从 `old.line_count()` 起仅扫描新增行，块内 `< start_line` 的前缀行在 `decode_cow` 之前跳过（不被解析/预览）
- **AND** 追加空字节/仅换行产生空行时不得 panic/漏行，结果保持旧最大值或正确新行值

#### Scenario: 旧缓存未初始化与旧结果 None 区分

- **WHEN** 旧源从未调用过 `latest_timestamp()`（`OnceLock` 未初始化），或已调用但结果缓存为 `None`（已初始化无时间戳），分别执行 `open_incremental` 后检查新源缓存状态并首次调用 `latest_timestamp()`
- **THEN** 旧缓存未初始化时，新源构造后缓存 MUST 仍为未初始化（不提前扫描/填充），首次调用结果与全量重扫新文件一致
- **AND** 旧缓存已初始化为 `None`（`get() == Some(&None)`）时允许只扫描后缀；若新后缀出现时间戳则新源首次调用返回该最大值，否则返回 `None`

#### Scenario: 截断、原地重写与重建路径

- **WHEN** 旧源后文件被截断（`size <= old.size`）或同 inode 前缀内容被改写（指纹不匹配，含更大文件 copytruncate/重写），随后通过重建路径打开新源（`SourceFile::open`/`open_validated`）
- **THEN** `open_incremental` 按既有错误语义拒绝（`InvalidData` / `AppendConflict`），不读取/复用旧缓存；重建源缓存为未初始化，首次 `latest_timestamp()` 结果只反映新文件内容且与全新打开源一致
- **AND** `cutoff_view` 独立空缓存，只统计视图前缀行的时间戳（含截断落在一行中间/恰好换行边界），与直接对前缀构建的源结果一致

#### Scenario: 增量仅扫后缀的计数证明与重编码缓存清空

- **WHEN** 旧源缓存已初始化后追加少量行并触发 `open_incremental` 的首次 `latest_timestamp()`；以及在测试构建（`#[cfg(test)]` 最小行计数探针）下分别观测增量扫描行数与全文件行数
- **THEN** 增量实际解码/解析行数 MUST 约为 `new.line_count() - start_line`（touched 场景包含最后一行），远小于全文件 `line_count()`，证明未全量重扫（结果同时与串行参考逐字段相等）；生产构建不启用计数逻辑
- **AND** `reindex_with_encoding` 重置 `latest_timestamp` 缓存；下一次调用按新编码重新全量扫描并返回与新建同编码源一致的结果（旧编码解析结果不得残留）
- **AND** 第二次及后续 `latest_timestamp()` 调用命中 `OnceLock` 缓存，不重复扫描（测试可用 `#[cfg(test)]` 计数探针验证仅一次初始化，不写脆弱绝对耗时断言）

### Requirement: 并发安全、worker 上限与嵌套调用

`latest_timestamp()` MUST 线程安全：多个线程并发首次调用 MUST 只触发一次初始化（`OnceLock::get_or_init` 语义），所有调用者获得一致结果，不出现数据竞争、死锁或 panic。并行扫描 MUST 复用 `loglayer_core::parallel` 的受控线程池并遵守 `configure_worker_limit` 的 1..=32 线程上限；`worker=1` 时 MUST 退化为顺序扫描且结果与多 worker 一致；在 `parallel::install` 内（同池 worker）嵌套调用 MUST 安全且不死锁。当前 `latest_timestamp` 无 `CancelToken` 语义 MUST 保持：冷扫描初始化期间不可取消，取消检查点/错误返回契约不变。

#### Scenario: 并发首次调用只初始化一次且结果一致

- **WHEN** 多个线程通过屏障同时首次调用同一 `SourceFile::latest_timestamp()`（大文件/多块源）
- **THEN** 所有线程返回相同的 `Option<NaiveDateTime>`，且初始化过程只执行一次（用 `#[cfg(test)]` 行计数/初始化探针或等价计数断言，不引入生产公共测试钩子）
- **AND** 初始化完成后并发后续调用均直接命中缓存、不阻塞不重复扫描；若初始化闭包 panic 不会留下半初始化值（后续调用可重试），且实现不新增可触发 panic 的 `unwrap`/越界路径
- **AND** `configure_worker_limit(1)` 与多 worker 下并发首次调用结果一致

#### Scenario: worker 上限与 worker=1 退化

- **WHEN** 分别调用 `configure_worker_limit(1)`、`configure_worker_limit(k)`（如 2/4/16）运行同一 `latest_timestamp()` 冷扫描（测试结束后恢复原配置），以及未配置线程池使用默认并行度的场景
- **THEN** 所有配置返回完全相同的 `Option<NaiveDateTime>`
- **AND** `configure_worker_limit(1)` 下任务在单线程受控池顺序执行（不额外派生超过上限的扫描线程），无死锁；切换配置后新的调用遵循新上限且不串扰；扫描只在当前配置线程池内并行，不生成无界线程/任务

#### Scenario: 同池嵌套 `parallel::install` 调用安全

- **WHEN** 在 `loglayer_core::parallel::install` 闭包内（实际位于受控池 worker 上）调用 `source.latest_timestamp()`，分别配置 `worker=1`、`worker=2`、`worker=4`，覆盖冷缓存与已缓存调用；以及 `compute_plan`/`apply_view` 的 `compile_condition` 调用链触发冷扫描
- **THEN** 嵌套调用全部在限定时间内完成、不死锁，返回与直接调用 `source.latest_timestamp()` 完全一致的结果
- **AND** 该确定性测试 MUST 直接在 `parallel::install` 内执行（不能只在宿主 `spawn_blocking` 中测）；同时验证嵌套 `par_iter` 在 worker=1 时顺序完成

#### Scenario: 取消与错误语义保持现状

- **WHEN** 在冷 `latest_timestamp()` 扫描期间触发 `compute_plan`/`apply_view` 的取消令牌（或请求被客户端取消/连接关闭）
- **THEN** `latest_timestamp()` 保持 `Option<NaiveDateTime>` 签名与无取消参数语义：冷扫描不中断、不返回新错误类型/不因取消返回错误 `Some`/`None`，完成后缓存结果；`compute_plan` 在其既有检查点（入口、base 之后、逐块扫描）仍按现状返回 `Cancelled` 并丢弃结果
- **AND** 不新增公共取消 API、不改变 `CoreError` 映射与 `apply_view` 错误码语义

### Requirement: `RELATIVE_TIME_FILTER` 语义、协议与前端不变

本次优化 MUST NOT 改变 `RELATIVE_TIME_FILTER` 的编译与过滤语义、配置校验（`anchor`/`unit`/`value`/`exclude_older` 与非法配置 no-op）、`exclude_older=false` 行为、cutoff 计算与越界处理，也不改变 RPC 协议类型、生成绑定或前端行为，并只做 `source.rs` 内部最小局部 diff。

#### Scenario: latest 锚点过滤结果与旧实现逐行一致

- **WHEN** 对含多种时间戳格式/缺失时间戳/混合新旧的源应用 `RELATIVE_TIME_FILTER`，配置 `anchor=latest` 的合法组合（`minutes`/`hours`/`days`、正数 `value`、`exclude_older=true/false`）及非法配置（非法 anchor/unit/value=0/负数/NaN/溢出/极值导致 cutoff 越界）
- **THEN** 可见行位图/行集合与旧单线程 `latest_timestamp` 基线逐字段完全一致；合法配置使用与逐行判定一致的 `"auto"` 时间格式解析；`exclude_older=false` 与非法配置按既有 no-op/全可见语义返回
- **AND** `anchor=now` 语义不受影响，`can_extend_plan_append` 对 `RELATIVE_TIME_FILTER` 仍返回 false（追加仍全量重算）

#### Scenario: 协议、API 与未提交改动边界

- **WHEN** 对比本次变更前后的 `SourceFile` 公共 API/字段、RPC 类型定义、生成类型文件与前端代码，以及检查工作区既有未提交改动
- **THEN** 不改 `SourceFile` 公共方法签名/字段/序列化、协议/生成类型/前端、依赖或版本号；`open_validated` 快路径与回退路径、`open`、`from_memory`、`cutoff_view`、`open_incremental` 均使用空 `OnceLock` 新缓存语义不变
- **AND** 不回滚/覆盖/格式化第 1/2/3 轮既有未提交改动，不 touch `access.rs`/`rpc.rs`/其它 OpenSpec 变更，不 commit、不升版本号、不发布、不归档

#### Scenario: 性能验收与回归口径

- **WHEN** Phase 2 在 1.3GB 基线文件上以 `worker=1/4/16` 复测冷 `latest_timestamp()`、`compute_plan` RELATIVE latest 冷/热与宿主 `apply_view` RELATIVE latest 冷/热，并在 256KB、4MB、空/仅 BOM、全行无时间戳大文件、增量追加场景做回归测量
- **THEN** `worker=4` 冷调用中位数相对 Phase 1 旧基线达到 ≥2.0× 加速、`worker=16` 达到 ≥3.0× 加速（原始数字与中位数记录在 `docs/BENCHMARKS.md`，未达标须说明原因）；第一次调用后第二次调用保持 O(1) 缓存命中
- **AND** 256KB/4MB/空/仅 BOM/缺时间戳大文件在 `worker=1` 下相对旧基线/参考不显著回退（目标 ≤10% 噪声或 ≤5ms 取较小者，单测不写硬耗时断言，以基准记录与结构/计数断言验收）；增量追加经计数探针证明只扫后缀

