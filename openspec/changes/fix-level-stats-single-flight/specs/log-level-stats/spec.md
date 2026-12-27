# Spec Delta

## ADDED Requirements

### Requirement: 原生宿主级别统计并发请求单飞去重

同一文件的多个并发 `get_log_level_stats` 请求在缓存未命中时 MUST 最多执行一次整文件扫描：首个请求在会话级单飞锁内扫描并写入缓存，其余请求等待后命中缓存返回相同结果（计入 `memory_hit`）；不同文件 MUST 使用独立锁可并行执行。扫描期间源版本变化时 MUST 不写入陈旧缓存并在锁内针对新版本重算。扫描 MUST 在会话状态锁外执行，不阻塞可见行读取。

#### Scenario: 同文件并发只扫描一次

- **WHEN** 对 120k 行日志并发发起两个 `GetLogLevelStats` 请求
- **THEN** 两个响应均包含正确级别计数
- **AND** 诊断 `cacheStats.level_stats.computed=1` 且 `memoryHit=1`

#### Scenario: 缓存已命中不重复扫描

- **WHEN** 同版本连续请求级别统计
- **THEN** 第二次直接命中缓存，`computed` 不增加
