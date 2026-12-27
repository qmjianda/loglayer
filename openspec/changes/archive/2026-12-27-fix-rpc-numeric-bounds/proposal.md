# Proposal

## Why

RPC 数值参数边界处理在多个入口不一致且缺少统一防线：

- `GetSearchResultsPage` 将 `count` 直接 `clamp(1, 200)`、`start_rank` 以 `max(0)` 归零，导致 `count <= 0` 仍返回 1 行、负起点返回第一页而不是空页，违背分页请求语义。
- `GetSearchMatchesRange` 把 `start_rank` 转为 `usize` 后对位图迭代器 `.skip(start)`，越界/极大起点会线性遍历全部匹配并在持会话锁期间浪费扫描；在 32 位平台 `u64 -> usize` 还会截断。
- `SetCacheConfig` 计算 `cache_size_mb * 1024 * 1024` 未做饱和处理，恶意/异常大值在调试构建触发整数溢出 panic，使单写者 actor 任务退出、后续 RPC 全部不可用。

## What Changes

- `GetSearchMatchesRange` 先以位图 `count` 做 O(1) 越界检查，再用 `select` 按目标 rank 直接取数（最多 10,000 条），并处理 rank 加法溢出。
- `GetSearchResultsPage` 对 `start_rank < 0` 或 `count <= 0` 返回空页，`count` 上限保持 200；起止加法使用饱和运算。
- `SetCacheConfig` 容量字节数改为 `saturating_mul`，极大值不再溢出崩溃。
- `ReadVisibleLines` 的 `count` 统一使用 `usize::try_from` 后钳制到 2,000，避免不同指针宽度平台截断差异。
- 新增先红宿主回归测试覆盖零/负/越界分页、极大缓存配置不崩溃与宿主持续可用。

## Capabilities

### Modified Capabilities

- `revisioned-workspace-state`：扩展“窗口与范围读取请求有界”要求，明确搜索分页零/负/越界参数返回空、越界起点 O(1) 处理及缓存配置整数溢出饱和钳制。

## Impact

- 宿主：`crates/loglayer-local/src/host.rs`、`state.rs`
- 协议/前端/版本号无变化
