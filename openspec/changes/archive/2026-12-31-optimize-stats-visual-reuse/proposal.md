## Why

宿主 `spawn_stats_job` 目前无论图层的统计输入是否变化，每次 `apply_view` / `set_decorations` / 编码或监视刷新提交后都会重新启动 `compute_layer_stats_with_cancel` 对整份源文件做并行全量扫描。前端把 HIGHLIGHT/ROWTINT 等渲染层的 `color`/`opacity` 等视觉配置变化通过 `apply_view` 发送；计划缓存已将这些视觉属性排除在 key 之外并直接命中，但统计仍会完整重扫。1.3GB / 22,919,353 行 release 基线（worker=4）实测仅把 HIGHLIGHT 的 `color` 从 `#ff0000` 改为 `#00ff00`：`apply_view` ack 7.7ms，但 909.1ms 后才收到新的 `statsFinished`，宿主消耗 3660ms CPU；连续拖动颜色选择器会周期性触发约 1s 的全文件统计扫描，占用后台线程并与前台读行竞争。

需要在**不改变 `StatsFinished` 事件内容/触发语义、图层统计语义、协议与前端**的前提下，识别统计实际依赖的输入键；当输入键与同一源版本上最近一次已完成统计相同，复用已缓存统计结果（仍按既有语义异步发布事件）而不重新扫描；任何实际影响统计的输入变化都必须重算，不能漏算或保留陈旧统计。

## What Changes

- 在 `loglayer-core::stats` 抽取与 `compute_layer_stats_with_cancel` 共用的输入归一化 helper，并增加统计输入键（结构化无碰撞类型，精确覆盖 `stats_matcher_for`/`level_config`/`compute_layer_stats_with_cancel` 实际读取的字段：源身份 generation/size/line_count/encoding/cutoff_bytes/content_fingerprint、按序有效图层 `enabled`/`id`/`kind`、LEVEL 的归一化 `levels`、非 LEVEL 的 `query`/`regex`/`caseSensitive`/`wholeWord`、父过滤角色、搜索的 `query`/`regex`/`case_sensitive`/`whole_word`）；明确排除 `name`/`groupId`/`isLocked`/`isCollapsed`/`isSystemManaged`（对统计的影响仅通过 `parse_layers` 折叠后的有效 `enabled` 体现）及 `color`/`opacity`/`invert`/`pattern`、渲染/JSON 字段、`mode`/`includeHidden` 等统计不读取的配置；不复用计划缓存键 `canonical_layers_key`。
- 在宿主 `Session` 增加单条有界统计缓存（最近一次被接受并发布的源版本 + 输入键 + `StatsFinished` 载荷）；仅在同一会话、同一源版本、同一输入键时复用，不缓存源内容或逐行数据，不做跨会话/全局缓存。
- `spawn_stats_job` 命中缓存时跳过全文件扫描，但仍递增 `stats_seq`、取消旧令牌/装新令牌，并与未命中路径共用同一最终发布 helper 在会话锁内校验/发布一次 `StatsFinished`（载荷与逐字段单独计算结果一致；命中不写缓存）；未命中保持现有并行扫描与取消并在接受后写入缓存；首次扫描未完成时视觉-only 变化允许取消重扫（不做在途 single-flight，列为 Non-Goal）。
- 关闭/移除、会话替换、源基线 Stale、编码切换与 watch 提交成功时清理缓存并沿既有取消路径取消令牌；源版本变化（watch append/rewrite/truncate、编码切换、cutoff、重开替换会话）与任何统计依赖输入变化均因 key 不匹配而重新计算。
- 增加核心/宿主确定性单测（视觉-only 复用不触发扫描、依赖变化重算、边界配置语义、生命周期/隔离、统一栅栏/取消与发布竞态、首次在途重扫语义）与 1.3GB 已完成缓存命中真实基线/实现后同轮旧新复测口径（原始值最小 append 到 `docs/BENCHMARKS.md`）；不改变协议/生成类型/前端/依赖/版本号，不提交/不归档。

## Capabilities

### New Capabilities

- `layer-stats-visual-reuse`: 定义统计输入键精确语义、视觉-only 变更复用最近一次已完成统计且仍按既有语义发布事件、依赖/源版本变化必须重算、缓存生命周期与隔离、取消/发布栅栏保留及性能/内存验收边界。

### Modified Capabilities

无。既有 `layer-stats-performance` 的并行扫描、取消与事件协议语义保持不变，本轮仅在其上增加“输入未变化时复用已完成结果”的优化能力。

## Impact

- 核心：`crates/loglayer-core/src/stats.rs`（新增统计输入键构建函数与共享输入归一化辅助/单测；不改变现有 `compute_layer_stats*` 数值/匹配/合并语义）。
- 本地宿主：`crates/loglayer-local/src/state.rs`（`Session` 新增 `stats_cache: Option<StatsCacheEntry>` 与唯一字面量初始化、`source_baseline_state()` Stale 时清理；`canonical_layers_key`/计划缓存键不改）与 `crates/loglayer-local/src/host.rs`（`spawn_stats_job` 命中/未命中分支与统一最终发布 helper、锁内发布、`CommitEncoding`/`CommitWatch` 成功提交清理、`cancel_session_jobs`/`take_session_cancel` 清理；既有第 2 轮 `stats_cancel`/`stats_seq`/锁内发布逻辑完整保留；不改 `watch.rs`）。
- 测试：`crates/loglayer-core/src/stats.rs` 与 `crates/loglayer-local/src/host.rs` 的 `#[cfg(test)]` 单测；性能基线用临时 Node RPC 脚本 + `/tmp/opencode/large_test.log` 测量后清理，临时脚本/大文件不入库。
- 协议/生成类型/前端/依赖/`access.rs`/`rpc.rs`/其他 OpenSpec 变更无改动；不升版本号、不发布、不 commit、不 archive；保留工作区第 1–9 轮全部未提交改动。
