# Spec Delta

## ADDED Requirements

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
