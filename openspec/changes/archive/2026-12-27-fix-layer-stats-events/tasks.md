# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `stats::tests::stats_counts_include_parent_filters_and_search_distribution` 与 `stats_normalize_distribution_and_decode_encoding`；stub 返回空 map 时失败。
- [x] 1.2 新增宿主 `stats_events_follow_applied_view_and_decorations` 与协议 camelCase 往返测试。

## 2. 实现

- [x] 2.1 `loglayer-core::stats::compute_layer_stats`：单次扫描、父过滤语义、20 桶归一化、编码感知、搜索虚拟图层。
- [x] 2.2 协议 `LayerStatsDto`/`RpcEventKind::StatsFinished` 并生成 TS 类型；RPC 订阅过滤包含 `StatsFinished`。
- [x] 2.3 宿主 `spawn_stats_job` 异步计算 + `stats_seq` 栅栏；接入 CommitPlan/SetDecorations/CommitEncoding/CommitWatch。
- [x] 2.4 前端 `TypedBridge` 分发 `statsFinished` 信号并补测试。

## 3. 验证

- [x] 3.1 核心/协议/宿主/前端目标测试转绿。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
