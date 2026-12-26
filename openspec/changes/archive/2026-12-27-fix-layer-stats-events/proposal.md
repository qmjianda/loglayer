# Proposal

## Why

前端 `App.tsx` 依赖 `statsFinished` 事件驱动图层列表匹配计数徽章与 Overview Ruler 图层分布，但原生 Rust 宿主从不发布统计事件（协议中也无对应事件）：

- `core::layers::layer_stats_map` 仅是无调用方的占位函数；`Bridge` 声明的 `statsFinished` 信号在 `dispatchEvent` 中从未发射；
- 用户启用 FILTER/HIGHLIGHT/ROWTINT/LEVEL 或搜索后，`layerStats` 始终为空，图层计数徽章显示 0、Overview Ruler 不显示图层分布；
- 旧 Python `StatsWorker` 语义（按前置 FILTER/LEVEL 父过滤条件计数、20 桶归一化分布、搜索虚拟图层 `search`、源编码解码后匹配）在新引擎缺失。

先红：新增核心 `stats::tests::compute_layer_stats_*`（stub 返回空 map 断言失败）与宿主 `stats_events_follow_applied_view_and_decorations`。

## What Changes

- 新增 `loglayer-core::stats`：`compute_layer_stats(source, layers, search)` 单次扫描统计各启用查询图层与 `search` 的匹配计数与 20 桶归一化分布；仅 FILTER/LEVEL 作为后续图层父过滤条件；禁用图层不统计；按源编码解码后使用既有 `LineMatcher`（含整词/大小写语义）；与旧 `StatsWorker` 一致忽略 `invert`。
- 协议新增 `RpcEventKind::StatsFinished { file_id, stats }` 与 `LayerStatsDto { count, distribution }` 并重新生成 TS 类型。
- 宿主在 `ApplyView`/`Search`（CommitPlan）、`SetDecorations`、编码切换（CommitEncoding）、文件监视刷新（CommitWatch）提交后异步重算统计；`Session.stats_seq` 栅栏丢弃过期结果；事件按文件名分组并遵守订阅过滤。
- 前端 `TypedBridge.dispatchEvent` 将 `statsFinished` 转为既有 `statsFinished.emit(fileId, JSON.stringify(stats))` 信号，供 `useBridge`/`App` 现有链路消费。

## Capabilities

### Modified Capabilities

- `layer-interaction`：图层匹配计数徽章/Overview Ruler 分布由宿主真实图层统计事件驱动，保持父过滤与编码语义。

## Impact

- 核心：`crates/loglayer-core/src/stats.rs`、`lib.rs`
- 协议：`crates/loglayer-protocol/src/rpc.rs`、`frontend/src/generated/rpc/*`
- 宿主：`crates/loglayer-local/src/host.rs`、`state.rs`、`rpc.rs`
- 前端：`frontend/src/bridge_client.ts` 及测试；不改版本号。
