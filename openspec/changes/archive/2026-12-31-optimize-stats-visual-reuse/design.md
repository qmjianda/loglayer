## Context

### 现有统计依赖的代码核对（以当前工作区第 1–9 轮未提交代码为准，非旧 HEAD）

#### 1. `LayerSpec`、`parse_layers` 与统计读取字段

`crates/loglayer-core/src/layers.rs:21-28` 当前结构：

```rust
#[derive(Debug, Clone)]
pub struct LayerSpec {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub enabled: bool,
    pub config: Map<String, Value>,
}
```

`LayerSpec` **不含** `is_system_managed`、`group_id`、`is_locked`、`is_collapsed`。`crates/loglayer-core/src/layers.rs:34-71` 的 `ParsedLayer` 临时保存 `group_id: Option<String>` 与 `is_system_managed: bool`，`spec: LayerSpec { id, kind, name, enabled, config }` 于第 68 行构造；`isLocked`/`isCollapsed` 在 `parse_layers` 中完全没有读取。第 81-107 行 `effectively_enabled` 在以下情况把最终 `spec.enabled` 置为 `false`：原始 `enabled=false`、`is_system_managed=true`、`depth > 64`（包含祖先成环），或任一祖先 `group_id` 对应图层最终禁用；无父/父不存在则保留。最终第 99-107 行仅把该有效布尔写回 `spec.enabled`。

因此，`isSystemManaged`/`groupId` **不是**无条件视觉-only：它们对统计的唯一可能影响已折叠进 `LayerSpec.enabled`，而 `compute_layer_stats_with_cancel` 只读取 `layer.enabled`（`stats.rs:95-98`）。若修改 `groupId`/`isSystemManaged` 使有效 `enabled` 改变，键会随有效任务增删而变；若仅在不改变有效 `enabled` 的父文件夹间移动（或不影响启用状态），统计任务不变。`isLocked`/`isCollapsed` 不进入 `LayerSpec`；`name` 在 `LayerSpec` 中但 `stats.rs` 从不读取。

#### 2. `stats.rs` 的实际读取字段（当前行号）

- `crates/loglayer-core/src/stats.rs:21-23` `bool_config`：`config.get(key).and_then(Value::as_bool).unwrap_or(false)`；缺失/非布尔均为 `false`。
- `stats.rs:25-39` `level_config(config)`：
  - `levels` 缺失或 `Value::Null` → 默认 `["INFO","WARN","ERROR","DEBUG","TRACE","FATAL"]`（`DEFAULT_LEVELS` 为 6 项）；
  - `Value::Array(items)` → `filter_map(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string).collect()`，保留顺序与重复项；过滤后为空 → `None`；
  - 其他类型（字符串/布尔/数字/对象）→ `None`；
  - `None` 时该 LEVEL 层没有 matcher、被跳过。
- `stats.rs:41-67` `stats_matcher_for(layer)`：
  - `layer.kind == "LEVEL"`（精确字符串比较）：只用 `level_config(&layer.config)` 生成 `\b(?:escaped levels joined by |)\b`，调用 `LineMatcher::compile(&pattern, true, false, false, false).ok()`；**不读取** LEVEL 层的 `query`/`regex`/`caseSensitive`/`wholeWord`/`color`/`opacity` 等其他 config 字段；
  - 其他 kind：`layer.config.get("query").and_then(Value::as_str)`（缺失/非字符串/空串 `""` → `None` 跳过；**不使用 `pattern` 字段**，`pattern` 仅属渲染/搜索层配置）；调用 `LineMatcher::compile(query, bool_config("regex"), bool_config("caseSensitive"), bool_config("wholeWord"), false).ok()`（第 59-66 行，`invert` 显式传 `false`，注释说明忽略 `invert`）；编译失败（非法正则）→ `.ok()` 为 `None` 跳过该层；`color`/`opacity`/`isSearch` 等完全未读取。
- `stats.rs:95-115` 任务循环：
  - 按 `layers` 原始顺序遍历；`if !layer.enabled || layer.id.is_empty() { continue; }`（第 96 行）；无有效 matcher 跳过（第 99-101 行）；
  - 每个有效任务保存 `id`、matcher 索引、当前 `active_filters`（父过滤索引）；
  - 第 112 行仅 `kind` 精确为 `"FILTER"` 或 `"LEVEL"` 的有效 matcher 才加入 `active_filters`；HIGHLIGHT/ROWTINT 等不成为后续父条件；
  - 结果最终以任务 `id` 写入 `BTreeMap<String, LayerStats>`，重复 id 后者覆盖前者。
- `stats.rs:116-132` 搜索任务：
  - `search.filter(|config| !config.query.is_empty())` 且 `LineMatcher::compile(&config.query, config.regex, config.case_sensitive, config.whole_word, false)` 成功时，才加入固定 id `"search"`、无父过滤的任务；
  - `SearchConfig` 定义于 `crates/loglayer-core/src/layers.rs:110-119`，字段为 `query/regex/case_sensitive/whole_word/mode/include_hidden`；`stats.rs:116-123` **只读取前四个字段**，从不读取 `mode` 与 `include_hidden`（`mode` 仅影响计划可见性、`include_hidden` 仅影响有效匹配集/折叠显示，统计始终扫描原始行）。空 query 的 `Some(cfg)` 与 `None` 等价；非法正则跳过 search 任务。
- `LayerMatcher` 编译参数见 `crates/loglayer-core/src/search.rs:24-63`；统计结果除此之外只依赖 `SourceFile` 的行内容/行号/总行数/编码（`std::fs` 之外的不可变快照）和 20 桶公式。

#### 3. 源版本身份与赋值路径（当前工作区）

统计输入键包含 `source.generation`、`source.size`、`source.line_count()`、`source.encoding`、`source.cutoff_bytes`、`source.content_fingerprint()`；需核对每个源变更路径：

| 路径 | 代码证据（当前工作区） | 结果 |
|:-----|:-----------------------|:-----|
| 打开文件 | `state.rs:1853-1855`：`let generation = state.generation.fetch_add(1, SeqCst) + 1; source.generation = generation;`；`state.rs:1885-1908` 将 `source` 与 `generation` 同时写入 `Session { source: Arc::new(source), generation, ... }` | 新 Session，`stats_cache` 初始化 `None`；generation 唯一 |
| 编码切换 `CommitEncoding` | `host.rs:1141`：`let new_generation = state.generation.fetch_add(1, SeqCst) + 1;`；`host.rs:1155-1164` `SourceFile::open_validated(..., new_generation, ...)`；`host.rs:550` `session.source = Arc::new(new_source);`；`host.rs:565` `session.generation = new_generation;` | generation 与 encoding（及 size/line_count/fingerprint）变化 → 键不同 |
| `CommitWatch` append/rewrite/truncate/replace | `host.rs:2311` 分配 `new_generation = state_for_job.generation.fetch_add(1, SeqCst) + 1`；`host.rs:2351` `watch::compute_refresh(&snapshot_for_job, meta, new_generation, ...)`；`watch.rs:245-267` append 大文件走 `SourceFile::open_incremental(&snapshot.source, Some(encoding), new_generation)`，其余/冲突/小文件走 `open_full*` 并传入 `new_generation`；`source.rs:1383-1423` `open_incremental` 设置 `size`（1413）、`encoding`（1414 沿用旧编码）、`content_fingerprint`（1408）、`generation`（1419 传入值）、`cutoff_bytes: None`（1422）、`index` 扩展（1405）；`watch.rs:136-137` `session.source = source; let new_generation = session.source.generation;`，`watch.rs:169` `session.generation = session.source.generation;`；`host.rs:713-714` `try_commit_refresh` 成功后第 749 行调用 `spawn_stats_job` | append：generation/size/line_count/fingerprint 均变；rewrite/truncate/replace：generation/size/line_count/fingerprint 变（可能有一个回退到旧值但 generation 必变）；键必不同 |
| `cutoff_view` | `source.rs:1153-1177` 设置 `size=effective`（1168）、`generation` 为传入值（1174）、`content_fingerprint` 为前缀指纹（1158/1175）、`cutoff_bytes: Some(effective)`（1177） | 键包含 cutoff_bytes/size/fingerprint/generation；视图变化键不同 |
| `SafeAppend`（磁盘追加但会话尚未提交 watch） | `state.rs:471-512` `source_baseline_state()`：元数据变化但前缀指纹一致返回 `SafeAppend`，不改 `session.source`；Stale 分支第 509-512 行取消 `stats_cancel` | 会话源快照未变；复用旧快照统计与旧实现重新扫描旧快照结果一致；watch 提交后 generation/size 变 → 键不同重算 |
| 同 generation 同大小原地改写 | 生产路径任何源提交都经 global generation `fetch_add` 分配新 generation；未提交的原地改写由 `source_baseline_state()` Stale 分支（第 499-512 行）拦截 | Stale 时清缓存/取消且不发布；同大小且同 mtime/ctime 的极短 tick 改写属于既有源基线限制（计划缓存同样依赖该基线），不新增风险面 |
| 重开/替换 | `state.rs:1885` 新 Session 初始化 `stats_cache: None`；`host.rs:3519-3534` `cancel_session_jobs` 替换旧会话；`host.rs:3548-3566` `take_session_cancel` 关闭移除 | 缓存随 Session 隔离/清除 |

**源身份字段中可能“保持不变但仍需重算”的分析**：所有生产源提交都会分配新 generation；因此实际提交后的源版本变化总会使 `generation` 变化，即使 rewrite 后 `size/line_count/content_fingerprint` 碰巧回到原值。`append` 至少改变 `generation/size/line_count/fingerprint`；编码切换改变 `generation/encoding`（在相同文件内容/大小下也因 encoding 和 generation 变化）；`cutoff` 至少改变 `cutoff_bytes/size/fingerprint/generation`；重开为新会话不共享缓存。反向的“generation 不变但统计需重算”只可能来自未提交的原地改写：若 `source_baseline_state()` 已检测到 Stale，则现有路径取消令牌并清缓存、拒绝复用与发布；若同大小同元数据 tick 未被 Stale 探测（既有源基线限制，计划缓存同样存在），本轮不新增比计划缓存更弱的假设。另：`SafeAppend` 不是会话源版本变化，旧快照内容未变，复用缓存对应旧快照是正确的；待 watch 提交后按上述 generation 变化重算。

#### 4. 宿主 `spawn_stats_job` 与第 2 轮取消/发布逻辑（当前工作区）

`host.rs:794-883` 现状：入口 `get_session`+`Arc::ptr_eq`；锁内 `source_baseline_state()==Stale` 返回、取消旧 `stats_cancel`、`stats_seq += 1`、安装新 `CancelToken`、克隆 `source/layers/search_config`；`tokio::spawn` 内 `spawn_blocking` 调用 `compute_layer_stats_with_cancel(..., Some(&token))`（测试中 `wait_publish_gate` 在 `spawn_blocking` 结果 Ok 后、发布锁之前第 834-837 行）；成功后在锁内按顺序 `stats_seq`（852）→ `source_baseline_state`（855）→ 令牌未取消（858）→ 构造 DTO 并**在会话锁内** `emit_rpc_event(StatsFinished)`（874-878）→ 清空本次 `stats_cancel`（881）。`host.rs:3519-3534` `cancel_session_jobs` 与 `host.rs:3548-3566` `take_session_cancel` 在会话锁内递增 `stats_seq` 并取消/取走 `stats_cancel`；`state.rs:509-512` 的 Stale 分支取消/取走 `stats_cancel`。触发点：`CommitEncoding`（596）、`CommitPlan`（690，含 `ApplyView`/`Search`）、`CommitWatch`（749）、`SetDecorations`（1364）；`open_file` 路径不触发统计。前端 `frontend/src/hooks/useLayerManagement.ts:185` 的 `layersFunctionalHash` 含 `config.color/opacity` 等，因此视觉变化仍触发 `apply_view`；`state.rs:1674` `canonical_layers_key` 忽略渲染层，仅计划缓存忽略视觉层，统计仍需独立键。

### Phase 1 真实基线测量（当前工作区代码，release，临时脚本已清理）

环境：WSL2 Linux x86_64，13th Gen Intel Core i5-13400（16 逻辑 CPU / 8 核），11GiB RAM；Node `v24.24.0`；`cargo build --release -p loglayer-local`（19.35s）；fixture `/tmp/opencode/large_test.log`（1,311,409,579 字节 / 22,919,353 行）；宿主默认 worker=4；临时 Node WebSocket RPC 驱动 `/tmp/opencode/stats_baseline.mjs`（Phase 1 结束已删除，不入库）。

口径：`open_file` 后订阅 `StatsFinished`；场景均在**首次统计已完成之后**（首次视图场景等其 `StatsFinished` 返回后才执行后续场景），记录 `apply_view` 到 ack（`ackMs`）、ack 到对应 `statsFinished`（`ackToStatsMs`）、总时间以及宿主 `/proc/<pid>/stat` 的 `utime+stime` 增量（100Hz tick 换算 ms）。**不包含“首次扫描尚未完成时再次视觉-only 变化”的在途场景**——该场景本轮按 Non-Goal 不在缓存命中验收内（见下文语义）。

原始结果（最后一次完整运行，未平均/未筛选）：

| 场景 | ackMs | ackToStatsMs | totalMs | 宿主 CPU ms | 结果 keys / counts |
|:-----|------:|-------------:|--------:|------------:|:-------------------|
| open_file（318.7ms，lineCount=22,919,353） | — | — | — | — | 打开路径不发 `statsFinished` |
| first_view_highlight（HIGHLIGHT query `ERROR`, color `#ff0000`） | 7.2 | 831.3 | 838.5 | 3310 | h1=3,819,892 |
| visual_color（仅 color `#00ff00`） | 7.7 | 909.1 | 916.8 | 3660 | h1=3,819,892 |
| visual_opacity（仅 opacity `0.5`） | 1.2 | 854.2 | 855.4 | 3410 | h1=3,819,892 |
| visual_name（仅 name 改名） | 1.5 | 861.7 | 863.1 | 3430 | h1=3,819,892 |
| repeat_same（同配置再次 apply_view） | 8.3 | 916.7 | 925.0 | 3520 | h1=3,819,892 |
| dep_query（query 改为 `[`，命中全部行） | 1.2 | 726.5 | 727.7 | 2890 | h1=22,919,353 |
| dep_regex_case_whole（query `error`, caseSensitive=true） | 3.8 | 817.4 | 821.2 | 3280 | h1=0 |
| dep_highlight_plus_level（加 LEVEL ERROR,WARN） | 851.3 | 1133.0 | 1984.3 | 7900 | h1=3,819,892, lv1=3,819,892 |
| visual_level_present_color（LEVEL 下仅改 HIGHLIGHT color） | 11.1 | 1176.2 | 1187.3 | 4730 | h1/lv1=3,819,892 |
| dep_search_query（加 search query `fail`） | 1028.3 | 1445.8 | 2474.1 | 9870 | h1/lv1/search=3,819,892 |
| dep_search_flag（search query `fail`, wholeWord=true） | 1056.6 | 1434.7 | 2491.3 | 9660 | h1/lv1=3,819,892, search=0 |
| visual_search_present_color（search 存在时仅改 HIGHLIGHT color `#0000ff`） | 1.2 | 1464.3 | 1465.5 | 5850 | h1/lv1=3,819,892, search=0 |
| dep_level_levels（LEVEL levels 改为 ERROR,INFO） | 1012.6 | 1413.4 | 2426.0 | 9680 | h1=3,819,892, lv1=7,639,785, search=0 |

说明：单 HIGHLIGHT 视觉-only（color/opacity/name/repeat）`ackToStats` 854.2–916.7ms、宿主 CPU 3290–3660ms（前一 run 最低 2.72 CPU 秒，基线约 0.7–0.9s / 2.7–3.7 CPU 秒）；带 LEVEL/search 时视觉-only `ackToStats` 1176.2–1464.3ms、CPU 4730–5850ms。`dep_*` 均正确改变 payload（count 0/全部行/7,639,785 等）且仍扫描。测量命令：`node /tmp/opencode/stats_baseline.mjs target/release/loglayer /tmp/opencode/large_test.log`（Phase 2 复测按同协议重跑，旧/新同轮原始数字记录到 `docs/BENCHMARKS.md` 最小 append，保留全部既有内容）。

## Goals / Non-Goals

**Goals:**

- 视觉-only 图层属性变化（`color`/`opacity`/`name`/`isLocked`/`isCollapsed`/不改变有效 `enabled` 的 `groupId` 等）在同源版本且**存在已完成缓存**时不触发新统计扫描；仍按既有触发/异步事件语义发布 `StatsFinished`，payload 与上次/单独计算逐字段一致。
- 任何实际影响统计的输入变化或源版本变化必须使键不匹配并重算，绝不静默返回陈旧统计；键必须与 `stats.rs` 归一化/匹配逻辑共享单一实现，确定性无碰撞，并证明键相等 ⇒ 结果逐字段相等。
- 保留第 2 轮 `stats_seq`、取消令牌、会话身份、源基线、锁内发布与令牌清理语义；命中/未命中共用同一最终栅栏实现，关闭/替换/Stale/新提交竞争下均不得发布旧/错事件。
- 缓存有界（每会话单条 O(layers) `LayerStatsDto` map，键只存小身份/配置值，不存源内容/位图/行数据）；会话/文件隔离；不改协议/前端/依赖/版本。
- 确定性单测覆盖键语义与字段矩阵、缓存命中/依赖变化/生命周期/隔离/竞态；1.3GB 基线以可复现临时脚本测量，Phase 2 将同轮旧/新原始值最小 append 到 `docs/BENCHMARKS.md`。

**Non-Goals:**

- **不实现 same-key 在途统计的 single-flight/等待复用**：若首次统计尚未完成（缓存为空）时发生视觉-only 变化，按现有取消语义取消旧任务并重新扫描最新配置（见 Decision 3.4）。性能验收只针对“已完成缓存命中”；不夸大首次/在途视觉变化的零扫描。
- 不缓存/复用尚未完成的在途统计结果；不实现多条目/LRU 统计缓存或跨会话/跨文件持久化缓存；不缓存源内容、解码文本、位图或逐行/匹配结果。
- 不改前端 `layersFunctionalHash`、不改 `apply_view`/`set_decorations` 协议或跳过视觉-only `apply_view`；不改计划缓存 `canonical_layers_key`/`plan_cache_key` 语义。
- 不改变统计匹配/父过滤/搜索/桶公式语义或 `StatsFinished` 事件结构/触发点；不在命中时抑制重复事件；不新增 RPC 命令/字段/错误码。
- 不优化 `compute_layer_stats` 本身并行/取消实现；不优化 `get_log_level_stats` 等其他扫描路径；不修改 `source.rs`/`watch.rs`/`render.rs`/`layers.rs`/前端/协议/依赖。

## Decisions

### 1. 每会话单条统计缓存（chosen）

在 `state.rs` 的 `Session` 新增：

```text
stats_cache: Option<StatsCacheEntry>
StatsCacheEntry {
    key: StatsInputKey,
    stats: BTreeMap<String, loglayer_protocol::LayerStatsDto>,
}
```

- 仅在 `Session::open_with_progress` 的现有唯一 `Session { ... }` 字面量（`state.rs:1885-1929`，`stats_cancel` 约 1924 行旁）初始化 `stats_cache: None`；无其他生产构造字面量（`watch.rs` 测试辅助经 `Session::open`）。
- 缓存只存密封键与 `LayerStatsDto` map（每任务 `count: u64` + 20 `f64`），O(任务数)，不存 `SourceFile`/`Arc<SourceFile>`/mmap/位图/行文本/图层对象；键只包含源身份的小字段（字符串/整数/布尔）和归一化任务配置，无源内容引用。
- 只在最终栅栏通过并在会话锁内发布 `StatsFinished` 时写入未命中计算结果；失败/取消/过期/Stale/键不匹配不写入、不覆盖既有缓存。命中不写缓存、不维护时间戳/TTL（失效只由键与生命周期清理决定）。
- 多文件/多会话各自持有 `Arc<Mutex<Session>>`，缓存随 Session 隔离；关闭/替换后旧 Session 被移除并释放；快照/导出/搜索读行不读取统计缓存。

### 2. 统计输入键：与 `stats.rs` 共享归一化 helper，确定性无碰撞

**强制单一事实源。** 在 `crates/loglayer-core/src/stats.rs` 抽取当前 `stats_matcher_for`/search compile 的输入读取为共享 helper，`compute_layer_stats_with_cancel` 与键构建都必须调用同一 helper：

```rust
// 与现有语义逐字对应（同文件私有或 pub(crate) 归一化，键构建公开函数调用它）
enum StatsMatcherInput {
    Levels(Vec<String>), // level_config 的归一化输出
    Query { query: String, regex: bool, case_sensitive: bool, whole_word: bool },
}
fn stats_matcher_input(layer: &LayerSpec) -> Option<StatsMatcherInput> {
    if layer.kind == "LEVEL" {
        return level_config(&layer.config).map(StatsMatcherInput::Levels);
    }
    let query = layer.config.get("query").and_then(Value::as_str)?;
    if query.is_empty() { return None; }
    Some(StatsMatcherInput::Query {
        query: query.to_string(),
        regex: bool_config(&layer.config, "regex"),
        case_sensitive: bool_config(&layer.config, "caseSensitive"),
        whole_word: bool_config(&layer.config, "wholeWord"),
    })
}
fn compile_stats_matcher(input: &StatsMatcherInput) -> Option<LineMatcher> { /* LEVEL pattern 或 Query compile，保持 .ok() 跳过失败 */ }

struct StatsSearchInput { query: String, regex: bool, case_sensitive: bool, whole_word: bool }
fn stats_search_input(search: Option<&SearchConfig>) -> Option<StatsSearchInput> {
    let cfg = search.filter(|cfg| !cfg.query.is_empty())?;
    Some(StatsSearchInput { query: cfg.query.clone(), regex: cfg.regex, case_sensitive: cfg.case_sensitive, whole_word: cfg.whole_word })
}
```

`compute_layer_stats_with_cancel` 第 95-132 行改为先 `stats_matcher_input(layer)` 再 `compile_stats_matcher(&input)`，搜索同样经 `stats_search_input` 再 compile；保持 `!enabled || id.is_empty()` 跳过、`kind` 精确 `"LEVEL"`/`"FILTER"` 分支、父过滤索引与编译失败跳过逐字不变。键构建**不得**复制 `query`/`levels`/bool 的读取规则；直接遍历同一序列：

```text
StatsInputKey {
  source: { generation: u64, size: u64, line_count: u64, encoding: String,
            cutoff_bytes: Option<u64>, content_fingerprint: String },
  layers: Vec<StatsLayerKey>, // 仅含通过 !enabled||id.is_empty() 且 stats_matcher_input 成功的层
  search: Option<StatsSearchInput>, // 非空 query 的 Some；否则 None
}
StatsLayerKey { id: String, kind: String, matcher: StatsMatcherInput, is_parent_filter: bool }
```

- `is_parent_filter = matches!(kind.as_str(), "FILTER" | "LEVEL")`；保留任务顺序/重复 id/重复层，`kind` 保留原字符串（使 kind 变化重算，即便两个非父渲染 kind 统计结果可能等价）。
- `enabled=false`/空 id/空 query（或非字符串）/LEVEL 无效 `levels`/非 LEVEL 无有效 query 的层不进入 `layers` 键条目；启用/禁用有效层会增删条目。`name`/`color`/`opacity`/`invert`/`pattern`/`isSearch`/JSON 字段/`mode`/`include_hidden` 从不读取，因而不进入键；`groupId`/`isSystemManaged` 仅在 `parse_layers` 折叠后改变有效 `enabled` 时影响键。
- **确定性无碰撞编码**：`StatsInputKey`/`StatsMatcherInput`/`StatsSearchInput` 为 Rust 结构体（`#[derive(Clone, Debug, PartialEq, Eq)]`，内部用 `Vec`/枚举/独立 `String` 字段），直接精确 `==` 比较，**不**把字段拼成带未转义分隔符的字符串（禁止 `"a|b"` 与 `"a","b"` 类碰撞），也不使用截断哈希作为相等判断。若需调试/测试输出键字符串，必须用 `serde_json` 规范化数组（键名排序/固定字段顺序）或长度前缀编码，仅作诊断，不参与缓存命中判断（命中只用结构体 `Eq`）。开放结构体字段私有、仅暴露构造/比较；不进入协议。
- **键相等 ⇒ 统计结果逐字段相等**：`source` 六个身份字段相同 + 各层有效 `id/kind/matcher/parent` 序列与 search 输入相同，则同一任务/父过滤/编译参数；regex 编译对相同输入确定性产生相同成功/失败与 matcher，`compute_layer_stats_with_cancel` 的其余输入只有源快照（解码/行号/总行数由源身份确定）与固定算法/worker 配置（结果与 worker 数无关，已有第 2 轮对拍测试），因此返回的 `BTreeMap` 键、count、20 桶 f64 完全一致。编译失败的层/搜索因键包含相同原始输入而在两份配置中同样被跳过；不会因键忽略编译成败而错复用。测试用 key→结果对拍与小配置矩阵固定该不变量（见测试策略）。

**源身份字段写入与重算边界**（核对表见 Context 3）：所有生产源提交在打开/`CommitEncoding`/`CommitWatch` 都通过 `state.generation.fetch_add` 分配新 generation，`open_incremental`/`open_full`/`cutoff_view` 将该 generation 写入 `SourceFile.generation`，`try_commit_refresh` 与 `CommitEncoding` 同步 `session.generation`；键同时包含 size/line_count/encoding/cutoff/content_fingerprint 作为额外防线。`SafeAppend` 未提交时旧快照未变，缓存对应旧快照；提交新版本后 generation/size 等变化重算。未提交的原地改写由 `source_baseline_state` Stale 分支取消/清缓存阻止复用；同大小同 mtime/ctime tick 的既有基线探测限制不在本轮改变。

### 3. `spawn_stats_job`：统一触发状态机与单一最终栅栏 helper

**3.1 结构（避免两份栅栏逻辑漂移）**

在 `host.rs` 抽出共享最终发布 helper（名称实现时可定），命中/未命中分支在取得结果后都调用同一函数，最终校验与锁内事件/缓存/令牌处理只维护一份：

```text
enum StatsJobOutcome {
    Computed(BTreeMap<String, LayerStats>), // 未命中扫描结果
    Cached,                                  // 命中：最终锁内重新读取当前 stats_cache 载荷
}

async fn finish_stats_job(state, file_id, session_arc, stats_seq, job_key, token, outcome) {
    // 1) 会话存在 + Arc::ptr_eq；否则返回（不触碰任何状态/令牌）
    // 2) let mut session = current_arc.lock();
    // 3) if session.stats_seq != stats_seq { return; } // 不动后来任务令牌
    // 4) if session.source_baseline_state() == Stale { return; } // 方法内 take/cancel 令牌并清缓存
    // 5) if token.is_cancelled() { session.stats_cancel = None; return; }
    // 6) let current_key = stats_input_key(&session.source, session.layers(), session.search_config.as_ref());
    //    if current_key != job_key { session.stats_cancel = None; return; } // 防御；seq 匹配才清本次令牌
    // 7) let stats_dto: BTreeMap<String, LayerStatsDto> = match outcome {
    //      Computed(stats) => {
    //          let dtos = stats.into_iter().map(...).collect();
    //          session.stats_cache = Some(StatsCacheEntry { key: job_key, stats: dtos.clone() });
    //          dtos
    //      }
    //      Cached => match &session.stats_cache {
    //          Some(entry) if entry.key == job_key => entry.stats.clone(),
    //          _ => { session.stats_cancel = None; return; } // 缓存被清/替换则丢弃，不发布
    //      }
    //    };
    // 8) state.emit_rpc_event(StatsFinished { file_id, stats: stats_dto }); // 仍持会话锁
    // 9) session.stats_cancel = None; // seq 未变，清本次令牌；新任务需先取同锁并递增 seq
}
```

**3.2 触发锁内状态机（命中/未命中均相同前缀）**

```text
spawn_stats_job(state, file_id, session_arc):
  current = state.get_session(file_id); if !ptr_eq(current, session_arc) return
  lock session:
    if session.source_baseline_state() == Stale { return }
    if let Some(prev) = session.stats_cancel.take() { prev.cancel() }
    session.stats_seq += 1
    let seq = session.stats_seq
    let token = CancelToken::new(); session.stats_cancel = Some(token.clone())
    let key = stats_input_key(&session.source, session.layers(), session.search_config.as_ref())
    if session.stats_cache.as_ref().is_some_and(|e| e.key == key):
        hit = true // 不在触发锁内克隆大对象；最终锁内重新验证/读取缓存
    else:
        hit = false
        capture source/layers/search 克隆（与现有路径相同）
  spawn tokio task(seq, key, token, hit, captured...):
    #[cfg(test)] done_guard(file_id, seq)
    if hit:
        #[cfg(test)] wait_publish_gate(file_id) // 与未命中共用确定性发布前暂停点
        finish_stats_job(..., Cached).await
    else:
        computed = spawn_blocking(|| compute_layer_stats_with_cancel(&source, &layers, search, Some(&token))).await
        match computed { Ok(Ok(stats)) => { #[cfg(test)] wait_publish_gate(file_id); finish_stats_job(..., Computed(stats)).await } _ => return }
```

- **为什么命中仍需 `stats_seq += 1`、取消旧令牌、装新令牌、异步任务 + 最终栅栏**：
  1. 命中触发时可能仍有此前不同键的扫描在途；若不递增 seq/取消旧令牌，旧扫描完成后会按旧 seq 通过栅栏并发布错误结果。取消旧令牌使其在检查点早停，seq 栅栏作为最终防线。
  2. 命中仍需被后续提交/关闭/替换/Stale 取消（令牌）并从发布栅栏拒绝（seq/ptr/baseline/键/缓存）；每次触发安装自己的令牌并清理，保持第 2 轮“最新触发拥有令牌”的不变量。
  3. 命中必须仍异步发布一次 `StatsFinished`（与旧实现每次触发都启动异步任务一致，不在提交处理函数内同步 emit）；测试钩子/UI 订阅时序兼容。命中快但仍然必须等最终锁内检查；不能直接使用触发时捕获的旧载荷发布——最终锁内重新校验 `current_key` 与 `stats_cache.key` 并读取当前缓存，若不匹配/被清则丢弃。
- **缓存命中是否写缓存/更新时间**：否。单条缓存键相同即载荷相同；命中只读取并克隆当前缓存载荷，不更新时间/顺序字段，不写入；未命中被接受时才覆盖 `stats_cache`。命中在最终锁发现缓存不存在/键不匹配时丢弃且不改缓存；未命中被拒绝时不改缓存。
- **事件次数/顺序**：每次未被取代的触发在结果可用后异步发布恰好一条；快速连续触发时，新触发在同一锁内取消旧令牌并递增 seq，旧任务（无论命中等待还是扫描）在最终栅栏被拒绝不发布，最终仅最新有效触发发布一条。若旧任务已先取得最终锁并发布，随后新触发提交再发布自己的事件（线性化顺序合法，与旧实现相同）。快速连续视觉-only 只应看到最后一条；不会重复/遗漏。
- **在途未完成时视觉-only 变更（明确语义）**：缓存为空（首次扫描尚在扫描/未发布）时视觉-only 提交 `hit=false`，按既有前缀取消旧令牌、`stats_seq` 递增、启动新的完整扫描；旧任务在检查点退出/被栅栏丢弃，绝不发布旧结果；新扫描完成后被接受并写缓存，之后的视觉-only 才命中。**不做 same-key 在途 single-flight**：实现需要共享在途结果/等待者并协调多次触发的令牌/seq/关闭/Stale/事件次数，复杂且超出本轮的“已完成结果复用”；本轮将其列 Non-Goal，测试固定该行为（首次扫描中变化允许重扫，但仅发布最新正确结果，不出现旧/错事件）。性能验收明确只测首次 `StatsFinished` 完成后的视觉-only 命中，不包含首次/在途场景。

**3.3 测试钩子**

- 核心现有 `stats.rs` `#[cfg(test)] test_hook`（`on_install/on_chunk/on_line` 计数、`lines_scanned/install_calls` 等）保留；可在其扩展 `cfg(test)` 的 compute 入口计数（按源 path 隔离、Guard 复位），用于断言命中路径核心扫描/安装计数零增长。
- 宿主现有 `host.rs` `stats_test_hook`（`arm_publish_gate`/`wait_publish_gate`、`arm_done`/`DoneGuard`，按 `file_id`/`(file_id,seq)` 隔离）把 `wait_publish_gate` 调到命中/未命中共享的异步发布前位置（计算完成后、调用 `finish_stats_job` 前；命中任务在任务入口/调用 `finish_stats_job` 前），使现有 `stats_publish_race...`/关闭/替换/Stale 测试与新增命中竞态测试都可确定性暂停；`done_guard` 仍包裹两条路径。全部仅 `#[cfg(test)]` 编译，release 无热路径开销；不写 sleep/耗时阈值。

### 4. 缓存生命周期与清理（`Session.stats_cache`）

| 路径 | 处理 | 证据/保证 |
|:-----|:-----|:----------|
| 打开/初始化 | `Session::open_with_progress` 唯一字面量初始化 `stats_cache: None` | 新会话无旧缓存；`state.rs:1885-1929` |
| 视觉-only 命中 | 读缓存、异步发布；不写缓存/不改时间字段 | 键相同载荷相同；缓存仍为单条 |
| 未命中完成发布 | 锁内写 `Some(StatsCacheEntry { key, stats: dtos.clone() })` 并 emit | 仅在最终栅栏通过后写；拒绝/取消/失败不写 |
| `CloseFile` / `take_session_cancel` (`host.rs:3548-3566`) | 除既有 `stats_seq += 1`、取消/取走 `stats_cancel` 外，`session.stats_cache = None` | 移除会话前清缓存；旧任务无法发布 |
| 会话替换 `cancel_session_jobs` (`host.rs:3519-3534`) | 除既有取消外 `session.stats_cache = None` | 旧会话缓存立即释放；新会话独立 |
| 源基线 Stale `source_baseline_state()` (`state.rs:471-512`) | 第 509-512 行取消/取走 `stats_cancel` 同时 `self.stats_cache = None` | 任意读路径/快照检测 Stale 即清缓存；`spawn_stats_job` 入口/收尾也走此函数 |
| `CommitEncoding` (`host.rs:550-565`) | 源替换/重置同源缓存时（`time_summaries`、`verified_append_meta` 附近）清 `session.stats_cache = None`；另 generation/encoding 变化使键不匹配 | 正确性由键不匹配保证，显式清用于尽早释放；不触碰 `watch.rs` |
| `CommitWatch` (`host.rs:713-714` 成功提交后) | 在 `try_commit_refresh` 返回 true 且持有会话锁时清 `session.stats_cache = None`；`try_commit_refresh` 已更新 source/generation/size 等使键不匹配 | 同上；仅 host.rs 局部改动，不改 `watch.rs` |
| 重开/替换为新文件 | 新 Session `stats_cache: None`；旧会话经 `cancel_session_jobs`/`take_session_cancel` 清 | 不同文件/会话不共享缓存 |
| 源版本变化但未显式清（防御） | 源身份键包含 generation/size/line_count/encoding/cutoff/fingerprint，任何键不匹配均不会复用 | 即使某路径未清也不会复用旧源结果 |
| 取消/过期/失败/Stale 的计算 | 不写、不覆盖缓存 | `finish_stats_job` 仅在通过全部检查后写 |

不得在 `Session::install_layers` 清缓存：`CommitPlan`/`SetDecorations` 在调用 `spawn_stats_job` 前会先用新图层更新 `session.layers`，缓存是否有效必须由 `stats_input_key` 对新旧有效输入比较决定（视觉-only 安装后键相同才能命中）。

### 5. 替代方案对比（含在途方案）

| 方案 | 优点 | 缺点/风险 | 结论 |
|:-----|:-----|:----------|:-----|
| A. `Session` 单条已完成结果缓存 + 共享归一化输入键（chosen） | 改动局部（stats.rs/state.rs/host.rs）；天然会话隔离；O(layers) 有界；不改协议/前端；保留取消/事件语义；易确定性单测 | 只复用最近一次已完成键；视觉变化在首次扫描未完成时仍重扫（明确 Non-Goal）；键需与 stats 同源（用 helper 抽取 + 对拍测试约束） | **采用** |
| B. 多条目/LRU 按源版本/键缓存 | 可复用更多历史配置 | 内存 O(条目×layers)；需淘汰/失效/跨版本隔离；本轮需求仅视觉-only 同源同键，单条已满足；不能复用未完成结果 | 不做 |
| C. 在途 same-key single-flight/等待已有扫描 | 首次连续视觉变化只扫一次 | 需跨触发共享待完成结果/等待者，协调 seq/令牌/取消/关闭/Stale/事件次数与缓存写入；触发与取消语义复杂、易漏发/错发；本轮只需已完成结果复用，先不引入 | 不做（Non-Goal） |
| D. 前端视觉-only 改走 `set_decorations`/跳过 `apply_view`/拆分 RPC | 减少一次 RPC | 改前端/协议；`set_decorations` 仍触发统计；外部客户端仍可重复；不能解决宿主重复扫描根因 | 不采用 |
| E. 减少 stats 触发点/仅很可能视觉变化不触发 | 表面简单 | 破坏每次提交事件语义；无法可靠区分 config 中视觉与统计字段（尤其 LEVEL/render query）；漏事件风险 | 不采用 |
| F. 命中不发布 `StatsFinished` | 延迟更低 | 破坏事件次数/触发语义，前端/测试依赖；与需求冲突 | 不采用 |
| G. 复用 `canonical_layers_key`/计划缓存键 | 无需新键 | 计划键完全忽略 HIGHLIGHT/ROWTINT/JSON 渲染层（统计要统计），且搜索键含 `mode`/排除 `include_hidden` 与统计依赖相反；会漏算或误扫描 | 禁止；独立 stats 键 |
| H. 前端/宿主防抖 | 降低触发次数 | 仍会全量扫描最终请求，改变触发时机/事件语义，无法保证视觉复用 | 不采用 |

### 6. 对抗式复核（先假设方案错误）

- **键双份维护漂移**：`stats_matcher_input`/`compile_stats_matcher`/`stats_search_input` 与 `compute_layer_stats_with_cancel` 共用；键构建只调用同一归一化函数，杜绝在键里重写 `query`/`levels` 规则；新增统计依赖若改 `stats.rs` 必须同时经过该 helper（设计约束+测试矩阵+键→结果对拍）。
- **碰撞/相等误判**：结构化键精确比较，无字符串拼接/哈希截断；字符串字段长度/边界由 Rust 类型保证，`a|b` vs `a`,`b` 不可能碰撞；测试包含分隔符/空串/重复/Unicode/敏感配置变体。
- **漏字段**：逐行核对 `stats.rs` 证据：非 LEVEL 不读 `pattern`，LEVEL 不读 query/flags，两者不读 `color/opacity/invert/isSearch` 等；search 不读 `mode/include_hidden`；`groupId`/`isSystemManaged` 仅通过 `parse_layers` 有效 `enabled` 影响；`isLocked`/`isCollapsed` 不在 `LayerSpec`。测试覆盖每项正反例（视觉键相等、依赖键不等、同键结果对拍）。
- **`levels` 边界**：缺失/`null` 默认 6 项；空数组/全非字符串/非数组 `None` 跳过而非默认；混合数组仅过滤保留字符串非空；重复/顺序保留。键与 matcher 同 helper；测试全矩阵并断言实际统计结果。
- **源版本竞态**：生产提交都分配新 generation 并同步 source/session；append 走 `open_incremental` 传 new_generation 且 size/fingerprint/line_count 变；rewrite/truncate 走 `open_full` 传 new_generation；编码走 `new_source`+`session.generation=new_generation`；Stale 清令牌+缓存并拒绝复用；`SafeAppend` 旧快照复用正确；同 metadata 改写既有基线限制已记录。测试覆盖 watch append/rewrite/truncate、编码切换、重开替换、Stale 无新视图触发。
- **命中/发布竞态**：统一 `finish_stats_job` 先 ptr_eq/seq→baseline→token→current key→cache 校验/写→锁内 emit→清令牌；命中不直接使用触发时快照载荷；新触发/关闭/替换/Stale 抢占时命中任务不发布也不误清后来令牌；命中任务与旧扫描交错只发布最新；事件次数逐触发最多一次，未取代则一次。
- **在途语义透明**：缓存为空/首次扫描中视觉-only 变化会取消旧扫描并重扫，已写入 Non-Goal、spec 场景与测试；性能验收只针对首次完成后的命中，不夸大。
- **内存/生命周期**：缓存仅 O(layers) DTO+键，无 SourceFile/位图/行内容；关闭/替换/Stale/源提交清理且键不匹配为防御；命中不更新/不累积；多会话隔离；快照/导出不读缓存。
- **测试钩子污染/漏测**：所有计数/暂停门仅 `#[cfg(test)]` 编译（核心按源路径/Guard，宿主按 file_id/seq），release 无开销；确定性断言为 compute 调用/scan installs/lines 零增长与事件 payload/条数，不写绝对耗时；现有 `stats_events_follow...`/`stats_publish_race...`/关闭/替换/Stale 测试继续通过。

### 7. 测试策略（Phase 2 ATDD 先红后绿；Phase 1 不实现生产/测试代码）

**核心（`stats.rs`，确定性、无耗时阈值）：**

- 输入键语义矩阵（先写并确认红）：
  - 视觉-only 键相等：`name`、`color`、`opacity`、`invert`、`pattern`、其他渲染/JSON 配置、`isLocked`/`isCollapsed`、不改变有效 enabled 的 `groupId`、以及缺失/非布尔/显式 false 的布尔配置等价、空 query 与无搜索等价（`None` vs 空 query）、search `mode`/`include_hidden` 切换；
  - 依赖键不等：非 LEVEL `query`、`regex`/`caseSensitive`/`wholeWord` 有效值；LEVEL `levels` 缺失/null/默认、空数组、混合数组（非字符串/空串/重复）、非数组；有效 `enabled`、`id`、`kind`、顺序（含重复 id/重复层）；search 非空 `query`/`regex`/`case_sensitive`/`whole_word`；源 `generation/size/line_count/encoding/cutoff_bytes/content_fingerprint` 任一变化；
  - `groupId`/`isSystemManaged`：用 `parse_layers` 构造父禁用/环/系统托管使有效 enabled 变化 → 键变且统计变；在有效父间移动不改 enabled → 键不变；`isLocked`/`isCollapsed` 被解析忽略。
  - **键→结果对拍**：对小源与多组图层/搜索变体（含 CRLF/多编码/重复 id/父过滤/非法正则/空任务），断言若两配置键相等则 `compute_layer_stats`（worker=1/4）逐字段相等；对列出的每个依赖变化断言键不等且统计与单独计算一致。不得只测键不测结果。
- 零扫描证明依赖宿主：核心 `test_hook` 计数可验证无任务不 install；宿主缓存复用通过宿主 miss 计数钩子（仅 cfg(test)）确认未调用 `compute_layer_stats_with_cancel`，并辅以核心 `lines_scanned/install_calls` 不增。
- 保持现有 stats 语义/并行/取消/多编码测试通过；不改变 `compute_layer_stats` 输出。

**宿主（`host.rs` / `state.rs`，先写并确认红）：**

- 视觉-only 缓存命中：首次 `ApplyView` 计算发布后，依次仅改 `color`/`opacity`/`name`（含带 LEVEL/FILTER+search 的组合）、重复相同配置、切换 search `mode`/`includeHidden`；断言每次仍 ack 并恰好异步发布一条 `StatsFinished`，payload 与首次/单独执行 `compute_layer_stats` 逐字段相等；宿主 miss/compute 计数与核心 install/lines 计数均不增加。空统计（无有效任务）也保持每次空载荷事件且不 install。
- 依赖变化：逐项修改非 LEVEL query/flags、LEVEL levels（含缺失/null/空数组/混合/重复/非数组/非默认列表）、有效 enabled（含通过 groupId/isSystemManaged 折叠）、id/kind/顺序、search query/flags、以及回退旧配置；断言重算计数增加、事件载荷为新配置正确结果、旧 key 消失/新 key 出现、未返回过期旧结果。
- 源版本/生命周期：watch append/rewrite/truncate（可复用/扩展既有 watch 测试辅助）、编码切换、重开替换、CloseFile、Stale（经 `GetFileInfo` 等读路径触发且不再触发新统计）；断言缓存清理/不可复用、旧任务取消退出、旧事件不发布；多文件/多会话交替隔离；快照/导出/读行结果不受缓存影响。
- 竞态（复用/扩展 `stats_test_hook::arm_publish_gate`/`arm_done`）：命中发布前暂停后新 `apply_view`（命中或扫描）抢占 → 旧命中不发布、仅最终最新事件正确；暂停后 CloseFile/会话替换/源 Stale → 不发布旧事件且不误清/覆盖；命中触发取消在途不同键扫描 → 旧扫描不发布；快速连续多次视觉-only/混合触发 → 每个未被取代触发不多发、最终仅一条正确事件；令牌在成功后清除、并发新任务不漏清/不误清（复用 `stats_publish_race...` 等既有测试逻辑）。
- **在途视觉-only（无缓存）**：首次视图扫描/发布前暂停（或用 scan hook 暂停）时发视觉-only 颜色变化 → 旧任务被取消/丢弃不发布，新触发走完整扫描并最终只发布最新正确结果；此场景明确允许重扫（断言计算计数增加/旧结果不出现，而不是断言零扫描），完成后再视觉-only 才断言零计算命中。
- 所有新/旧测试使用确定性屏障/计数，无 `sleep` 轮询或绝对耗时阈值；测试钩子 release 不编译、Guard 复位、按 file/seq 隔离避免并行干扰。

**性能验收（不写脆弱单测阈值）：**

- Phase 2 同轮旧/新（当前实现 vs 改造后）使用同一 1.3GB fixture/协议脚本与相同环境：首次 `StatsFinished` 完成后测视觉-only 单 HIGHLIGHT（color/opacity/name/repeat）与带 LEVEL+search 的视觉效果；目标 `ackToStatsMs ≤50ms`、宿主 CPU 窗口 `≤100ms`（相对基线 0.85–0.92s / 3.29–3.66 CPU 秒及带层 1.18–1.46s / 4.73–5.85 CPU 秒均 ≥10× 改善），`ackMs` 不回归；依赖变化（query/case/wholeWord/LEVEL/search）仍实际扫描并产生新正确 payload（延迟约扫描量级），记录原始值/命令到 `design.md` 或 `docs/BENCHMARKS.md` 新章节（对 `docs/BENCHMARKS.md` 仅最小 append，保留既有全部内容，不重排/不覆盖第 1–9 轮改动）；临时脚本/大文件不提交，结束清理。首次/在途视觉-only 不在零扫描目标内。

**验证与约束：**

- 命令：`cargo check --workspace`、`cargo test --workspace`、`npm run protocol:check` 全绿；协议生成类型无漂移；不改前端/依赖/版本号/字段；不 touch `access.rs`/`rpc.rs`/其他 OpenSpec。
- 仅允许最小局部 diff：`crates/loglayer-core/src/stats.rs`、`crates/loglayer-local/src/state.rs`、`crates/loglayer-local/src/host.rs` 及相关测试（`#[cfg(test)]`）、必要时 `design.md`/`docs/BENCHMARKS.md` append；不格式化/回滚/覆盖第 1–9 轮未提交改动（host.rs/state.rs/stats.rs/source.rs/render.rs/layers.rs/frontend/docs/openspec archive 等）；不改 `watch.rs`（源提交清理放 host.rs）；不 commit、不 archive、不升版本、不发布。

## Migration Plan

无协议/数据迁移。Phase 2 按 `tasks.md`：先写核心键矩阵/对拍与宿主命中/依赖/生命周期/竞态/在途红灯测试（当前实现应失败），再最小实现 `stats.rs` 共享归一化 helper 与结构化无碰撞键、`state.rs` `stats_cache` 字段/初始化/Stale 清理、`host.rs` 统一 `finish_stats_job` 栅栏与命中/未命中分支、源提交/关闭/替换清理及仅测试钩子；转绿后运行验证命令与 1.3GB 同轮旧/新基准，记录到 `docs/BENCHMARKS.md` 最小 append；运行 `npx --no-install openspec-cn validate optimize-stats-visual-reuse --strict`。回滚仅需还原三个 Rust 源文件本轮最小改动与可选文档 append。

## Open Questions

无阻塞问题。实现细节已定：键采用私有字段结构化类型（非拼接字符串、非哈希）并精确 `Eq`；命中路径与未命中路径共用 `finish_stats_job` 最终栅栏；在途 same-key 不复用、取消重扫；源提交清理仅放 `host.rs` 不触碰 `watch.rs`。剩余命名（helper/字段名）在实现时按最小 diff 与现有风格确定。
