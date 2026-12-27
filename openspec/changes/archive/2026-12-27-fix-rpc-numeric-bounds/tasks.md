# Tasks

## 1. 复现（红）

- [x] 1.1 在 `host::tests` 新增 `rpc_numeric_bounds_clamp_negative_zero_and_overflow_requests`：旧实现 `count=0`/负 count/负 start_rank 返回 1 行、`u64::MAX` 缓存配置溢出。
- [x] 1.2 运行目标测试确认失败（红）。

## 2. 实现

- [x] 2.1 `GetSearchMatchesRange` 越界 O(1) + `select` 按 rank 取数 + `checked_add` 溢出保护。
- [x] 2.2 `Session::search_results_page` 对负起点/非正 count 返回空页并保持 200 上限；`ReadVisibleLines` 统一 `usize::try_from` 钳制。
- [x] 2.3 `SetCacheConfig` 使用 `saturating_mul` 防止整数溢出导致 actor panic。

## 3. 验证

- [x] 3.1 目标测试转绿；全量 `cargo test --workspace`、`cargo check --workspace`、`perf_gate` 通过。
- [x] 3.2 `openspec-cn validate fix-rpc-numeric-bounds --strict` 通过并归档主规范。
- [x] 3.3 推送分支、PR CI + light E2E 全绿后合并。
