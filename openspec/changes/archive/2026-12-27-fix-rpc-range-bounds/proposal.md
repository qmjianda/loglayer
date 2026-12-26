# Proposal

## Why

原生宿主两个 RPC 读取命令直接信任客户端传入的范围参数，可能产生无界响应/内存占用：

- `read_visible_lines` 把 `count.max(0) as usize` 原样传给 `Session::read_visible_lines`：对 2290 万行文件请求 `count=10_000_000` 会一次性分配并序列化数百万行（远超前端可见窗口需求）；
- `get_search_matches_range` 把 `count as usize` 原样传给 `matches.iter().take(...)`：`count=u64::MAX` 会把全部搜索匹配收集进响应（2290 万匹配 ≈ 巨型 JSON 帧）；`start_rank as usize` 在 32 位目标上还可能截断。

前端正常需求远小于这些量级（虚拟滚动窗口 + 少量搜索分页），请求上限只约束异常/恶意调用，不改变正常交互。

先红：`host::tests::read_visible_lines_and_search_range_clamp_oversized_requests` 初始失败：12,000 行文件请求 `count=1_000_000` 返回 12,000 行（期望限制为 2,000 行）。

## What Changes

- 新增 `MAX_VISIBLE_LINE_WINDOW = 2_000` 与 `MAX_SEARCH_MATCHES_RANGE = 10_000` 上限。
- `ReadVisibleLines` 的 `count` 经 `max(0)` 后钳制到 2,000；`GetSearchMatchesRange` 的 `count` 钳制到 10,000，`start_rank` 用 `usize::try_from` 防溢出。
- 新增宿主测试验证超大可见窗口截断、正常小窗口不受影响、超大搜索范围截断且首项正确。

## Capabilities

### Modified Capabilities

- `revisioned-workspace-state`：类型化 RPC 的窗口/范围读取必须有界，防止单请求无界分配与超大响应帧。

## Impact

- 宿主：`crates/loglayer-local/src/host.rs`
- 协议/前端无变化、不改版本号。
