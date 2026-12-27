# Spec Delta

## ADDED Requirements

### Requirement: 清理缓存与在途级别统计扫描的顺序一致性

`clear_cache` MUST 等待各会话在途的级别统计单飞扫描释放会话级单飞锁后再清空该会话的级别统计缓存；等待期间 MUST NOT 持有会话状态锁。清理完成后再次请求 `get_log_level_stats` MUST 未命中缓存并重新扫描（`computed` 增加），不得因在途扫描在清理后回写缓存而返回旧缓存。

#### Scenario: 在途扫描期间清理缓存

- **WHEN** 某文件的级别统计扫描正在单飞锁内执行（或单飞锁被持有）时调用 `ClearCache`
- **THEN** `ClearCache` 等待该会话单飞锁释放后才清空缓存并返回
- **AND** 紧接着的下一次 `get_log_level_stats` 重新扫描文件（`computed` 增加 1、`memory_hit` 不增加）

#### Scenario: 无在途扫描的清理保持既有语义

- **WHEN** 无在途统计扫描时调用 `ClearCache` 再请求 `get_log_level_stats`
- **THEN** 缓存被清空并重新计算，结果与清理前一致
