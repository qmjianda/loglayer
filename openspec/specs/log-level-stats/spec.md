# Spec: log-level-stats

## Purpose

定义文件级日志级别统计的可信口径与性能契约：按行计数、进程内缓存与失效、并发去重，以及前端只接受当前激活文件统计结果的竞态约束。

## Requirements

### Requirement: 按行计数与级别优先级

系统 SHALL 以"行"为统计单位计算文件级日志级别分布：每一行最多计入一个级别，优先级为 `FATAL > ERROR > WARN > INFO > DEBUG > TRACE`，级别识别大小写不敏感。响应字段名（`FATAL`/`ERROR`/`WARN`/`INFO`/`DEBUG`/`TRACE`）保持不变。

#### Scenario: 同一行重复 token 只计一次
- **WHEN** 一行内容为 `ERROR ERROR something failed`
- **THEN** `ERROR` 计数增加 1
- **AND** 不会因为出现两次而增加 2

#### Scenario: 多级别行归入最高优先级
- **WHEN** 一行同时包含 `WARN` 与 `ERROR`
- **THEN** 该行只计入 `ERROR`
- **AND** `WARN` 计数不因该行增加

#### Scenario: 大小写不敏感
- **WHEN** 一行内容为 `error lower case`
- **THEN** 该行计入 `ERROR`

#### Scenario: 各级别计数之和不超过有级别的行数
- **WHEN** 对任意文件完成统计
- **THEN** 各字段计数之和等于"至少包含一个级别 token 的行数"
- **AND** 不会超过文件总行数

### Requirement: 统计缓存与失效

系统 SHALL 缓存文件级级别统计，缓存键包含文件真实路径、文件大小与修改时间；命中缓存时 SHALL NOT 启动 ripgrep 扫描。文件大小或修改时间变化时，对应缓存 MUST 失效并在下次请求时重新计算。缓存容量 SHALL 有上限并按最近使用淘汰。

#### Scenario: 缓存命中跳过扫描
- **WHEN** 同一文件在未发生变化的情况下连续请求两次统计
- **THEN** 第二次请求直接返回缓存结果
- **AND** 不启动新的 ripgrep 进程

#### Scenario: 文件变化使缓存失效
- **WHEN** 文件大小或修改时间发生变化后再次请求统计
- **THEN** 系统重新扫描文件并返回新结果
- **AND** 旧缓存条目不再被使用

#### Scenario: 缓存容量有界
- **WHEN** 请求统计的文件数量超过缓存上限
- **THEN** 系统按最近最少使用淘汰旧条目
- **AND** 缓存占用不会随文件数量无界增长

### Requirement: 并发统计请求去重

系统 SHALL 对同一文件的并发统计请求去重：同一缓存键最多只有一个扫描在执行，其余请求等待并复用该结果。不同文件的统计请求 SHALL 可以并行执行，互不阻塞。

#### Scenario: 同一文件并发请求只扫描一次
- **WHEN** 同一文件同时收到多个统计请求
- **THEN** 只启动一次 ripgrep 扫描
- **AND** 所有请求返回相同结果

#### Scenario: 不同文件并发不互相阻塞
- **WHEN** 文件 A 与文件 B 同时请求统计
- **THEN** 两个文件的扫描可以并行进行
- **AND** 一个文件的扫描失败或超时不影响另一个文件返回结果

### Requirement: 统计缓存可观测与可清理

系统 SHALL 在诊断接口中暴露统计缓存的命中与未命中次数；清理缓存的操作 SHALL 同时清理统计缓存。

#### Scenario: 诊断接口展示统计缓存指标
- **WHEN** 调用 `/api/diagnostics`
- **THEN** 返回结果包含统计缓存的 hit 与 miss 计数

#### Scenario: 清理缓存同时清理统计缓存
- **WHEN** 调用 `/api/cache/clear`
- **THEN** 统计缓存被清空
- **AND** 后续统计请求重新扫描文件

### Requirement: 原生宿主级别统计的最高优先级与单次扫描

Rust 宿主处理 `get_log_level_stats` MUST 以单次文件扫描统计级别：每行最多计入一个级别，按 `FATAL > ERROR > WARN > INFO > DEBUG > TRACE` 取该行出现的最高优先级 token（大小写不敏感、词边界语义与既有实现一致），同一行重复 token 只计一次；结果字段始终包含六个级别键。

#### Scenario: 同一行多个级别归入最高优先级

- **WHEN** 行内容为 `WARN slow then ERROR boom`
- **THEN** 该行只使 `ERROR` 增加 1，`WARN` 不增加

#### Scenario: 重复与大小写变体只计一次

- **WHEN** 行内容为 `ERROR ERROR repeated` 或 `fatal lower case`
- **THEN** 分别只使 `ERROR`、`FATAL` 增加 1

#### Scenario: 高优先级覆盖低优先级

- **WHEN** 行同时含 `DEBUG` 与 `TRACE`
- **THEN** 只计入 `DEBUG`，`TRACE` 不增加

### Requirement: 原生宿主级别统计按源版本缓存且不持锁重扫

`get_log_level_stats` MUST 按源版本（generation + size）缓存统计结果：同一版本重复请求直接命中缓存且不重新扫描；文件监视更新产生新版本后 MUST 失效重算；`clear_cache` MUST 同时清空所有会话的级别统计缓存。未命中时的全量扫描 MUST 在会话锁外（阻塞线程池）执行，不得阻塞同会话可见行读取；诊断 `cacheStats.level_stats` MUST 记录 `memoryHit` 与 `computed`。

#### Scenario: 重复请求命中缓存

- **WHEN** 对未变化的已打开文件连续调用两次 `get_log_level_stats`
- **THEN** 第二次直接返回缓存结果
- **AND** 诊断 `cacheStats.level_stats` 从 `(memoryHit=0, computed=1)` 变为 `(memoryHit=1, computed=1)`

#### Scenario: 文件版本变化后重算

- **WHEN** 文件追加新行并通过 `check_file_watch` 提交新版本后再次请求统计
- **THEN** 统计包含新增行的级别计数
- **AND** 诊断 `computed` 增加 1

#### Scenario: 清理缓存后重算

- **WHEN** 调用 `clear_cache` 后再次请求统计
- **THEN** 缓存被清空并重新计算
- **AND** 诊断 `computed` 增加 1

### Requirement: 原生宿主级别统计并发请求单飞去重

同一文件的多个并发 `get_log_level_stats` 请求在缓存未命中时 MUST 最多执行一次整文件扫描：首个请求在会话级单飞锁内扫描并写入缓存，其余请求等待后命中缓存返回相同结果（计入 `memory_hit`）；不同文件 MUST 使用独立锁可并行执行。扫描期间源版本变化时 MUST 不写入陈旧缓存并在锁内针对新版本重算。扫描 MUST 在会话状态锁外执行，不阻塞可见行读取。

#### Scenario: 同文件并发只扫描一次

- **WHEN** 对 120k 行日志并发发起两个 `GetLogLevelStats` 请求
- **THEN** 两个响应均包含正确级别计数
- **AND** 诊断 `cacheStats.level_stats.computed=1` 且 `memoryHit=1`

#### Scenario: 缓存已命中不重复扫描

- **WHEN** 同版本连续请求级别统计
- **THEN** 第二次直接命中缓存，`computed` 不增加

### Requirement: 清理缓存与在途级别统计扫描的顺序一致性

`clear_cache` MUST 等待各会话在途的级别统计单飞扫描释放会话级单飞锁后再清空该会话的级别统计缓存；等待期间 MUST NOT 持有会话状态锁。清理完成后再次请求 `get_log_level_stats` MUST 未命中缓存并重新扫描（`computed` 增加），不得因在途扫描在清理后回写缓存而返回旧缓存。

#### Scenario: 在途扫描期间清理缓存

- **WHEN** 某文件的级别统计扫描正在单飞锁内执行（或单飞锁被持有）时调用 `ClearCache`
- **THEN** `ClearCache` 等待该会话单飞锁释放后才清空缓存并返回
- **AND** 紧接着的下一次 `get_log_level_stats` 重新扫描文件（`computed` 增加 1、`memory_hit` 不增加）

#### Scenario: 无在途扫描的清理保持既有语义

- **WHEN** 无在途统计扫描时调用 `ClearCache` 再请求 `get_log_level_stats`
- **THEN** 缓存被清空并重新计算，结果与清理前一致
