# Tasks

## 1. 复现（红）

- [x] 1.1 新增宿主 `concurrent_level_stats_requests_scan_once`；初始 `computed=2`（期望 1）。

## 2. 实现

- [x] 2.1 `Session.level_stats_lock` 单飞锁 + `GetLogLevelStats` 锁内二次缓存检查/锁外扫描/版本变化重算循环。

## 3. 验证

- [x] 3.1 新测试转绿且既有级别统计测试通过。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
