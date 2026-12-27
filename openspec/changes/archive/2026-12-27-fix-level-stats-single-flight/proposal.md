# Proposal

## Why

`log-level-stats` 规范要求「同一文件的并发统计请求去重：同一缓存键最多只有一个扫描在执行，其余请求等待并复用该结果；不同文件并行」。原生 Rust `GetLogLevelStats` 走无锁读路径并直接检查 `session.level_stats_cache`，缓存未命中时每个并发请求都会各自 `spawn_blocking(count_log_levels)`，导致同一文件重复整文件扫描（实测两个并发请求 `cacheStats.level_stats.computed=2, memoryHit=0`）。

先红：新增宿主 `concurrent_level_stats_requests_scan_once`，120k 行文件并发两次 `GetLogLevelStats` 时当前 `computed=2`（期望 1、memoryHit=1）。

## What Changes

- `Session` 新增 `level_stats_lock: Arc<tokio::sync::Mutex<()>>` 单飞锁（每会话独立，不同文件不互相阻塞）。
- `GetLogLevelStats` 获取单飞锁后循环：再次检查当前 `(generation,size)` 缓存命中则记 `memory_hit` 直接返回；未命中则在会话锁外 `spawn_blocking` 扫描并记 `computed`；扫描后若源版本变化则不写陈旧缓存，保持锁内针对新版本重算。
- 仍保持 `clear_cache`/编码切换/监视刷新后的缓存失效语义与不阻塞可见行读取的锁外扫描。

## Capabilities

### Modified Capabilities

- `log-level-stats`：同一文件并发级别统计请求只执行一次扫描，等待请求复用结果并计入 memoryHit。

## Impact

- 本地宿主：`crates/loglayer-local/src/state.rs`、`crates/loglayer-local/src/host.rs`
- 协议/前端无变化、不改版本号。
