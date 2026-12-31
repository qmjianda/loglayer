## Context

### 现状调用链与热点（代码行号证据）

- `layers.rs::compute_base_visible_bitmap_observed`（约 1070 行）先同步遍历图层并调用 `compile_condition(layer, source)`（`layers.rs:1078-1093`，调用点 `1087`）；`RELATIVE_TIME_FILTER` 分支（`layers.rs:437-504`）在 `anchor=="latest"` 且 `exclude_older==true` 时调用 `source.latest_timestamp()`（`layers.rs:483-484`）计算 `cutoff`。之后才在非有序路径通过 `parallel::install` 对各块并行计算可见位图（`layers.rs:1143-1147`）。因此当前真实调用链中 `latest_timestamp()` 位于 `parallel::install` 之外。
- 宿主 `apply_view` 在 `tokio::task::spawn_blocking` 中调用 `compute_plan_with_summaries_and_progress`（`host.rs` 约 1989–2060 行）；`plan.rs:126-153` 的 `compute_plan_with_summaries_and_progress` 先做取消检查（`134-136`），随后调用 `compute_base_visible_bitmap_with_summaries_and_progress`（`142-153`），其内部走 `compute_base_visible_bitmap_observed`（`layers.rs:672-681`），因此冷 `latest_timestamp()` 发生在宿主 `spawn_blocking` 线程上、进入 `layers.rs:1143` 的受控池 `install` 之前。
- `required_time_summary_formats`（`layers.rs:599-613`）只收集 `TIME_RANGE_FILTER`，因此 `RELATIVE_TIME_FILTER` 不构建块时间摘要；每次 `apply_view` 走到 `latest_timestamp()`（首次冷扫描，后续命中 `OnceLock` 缓存），逐行 `relative_matches` 仍调用 `parse_time_for_filter(content, "auto")`（`layers.rs:623`）。
- `SourceFile::latest_timestamp()`（`source.rs:974-988`）在 `OnceLock::get_or_init` 内单线程 `for (_, bytes) in self.raw_lines()`，逐行 `decode_cow`（`979`）+ `parse_time_for_filter(&text, "auto")`（`980`），取最大 `NaiveDateTime`。
- `SourceFile::open_incremental`（`source.rs:1094-1161`）关键旧逻辑：
  - `touched_last_line = old.line_count() > 0 && !old.data().ends_with(old.index.line_break)`（`1117-1118`）。
  - 新源构造时 `latest_timestamp: OnceLock::new()`（`1132`），**不继承旧缓存**。
  - 仅当 `old.latest_timestamp.get()` 为 `Some(old_latest)` 时（`1136`）计算 `start_line = touched_last_line ? old.line_count().saturating_sub(1) : old.line_count()`（`1138-1142`），用 `RawLineIter::from_start`（`start_line==0`）或 `RawLineIter::from_line(..., start_line)`（`1143-1147`）顺序扫描 `[start_line, new.line_count)`，逐行 `decode_cow` + `parse_time_for_filter(..., "auto")` 与旧值取 max，最后 `let _ = source.latest_timestamp.set(latest);`（`1158`）。
  - 若旧缓存未初始化（`old.latest_timestamp.get()` 为 `None`，含“从未调用过 `latest_timestamp()`”或“已调用且结果为 `None` 但 `OnceLock` 已初始化为 `Some(None)`”——注意 `get()` 对已初始化 `None` 返回 `Some(&None)`，两者需区分），新源保持未初始化，不提前扫描/填充缓存；首次调用再走完整扫描。
- `cutoff_view`（`source.rs:915-941`，`latest_timestamp: OnceLock::new()` 在 `938`）、`reindex_with_encoding`（`990-1000`，重置在 `998`）、`open`（`836-875`，空缓存在 `872`）、`from_memory`（`878-912`，空缓存在 `909`）、`open_validated` 的新快路径（`696-825`，空缓存在 `768`；其余回退调用 `Self::open`）均从空缓存开始。
- `parse_time_for_filter`（`time_index.rs:86-97`）按 `time_format_key` 支持 `iso`/`standard`/`unix`/`auto`；`latest_timestamp` 固定传 `"auto"`，且 `RELATIVE_TIME_FILTER` 的 `compile_condition`（`layers.rs:484`）与 `relative_matches`（`layers.rs:623`）都固定 `"auto"`（该图层配置无 `time_format` 字段）。
- `SourceFile::chunk_ranges_from(from_line)`（`source.rs:1056-1090`）按约 1MiB 稀疏检查点切分与 `[from_line, line_count)` 相交的块：若首块检查点 `cp.line < from_line`，仍返回该块（`line_start = cp.line`、`line_end` 为下一检查点行或 `total`），`bytes` 从块首开始；只有当 `line_end <= from_line` 或 `from_line >= total` 时才不返回。`RawLineIter::from_chunk`（`414-417`）从给定块字节与 `line_start` 起逐行推进；`RawLineIter::from_line`（`409-412`）通过 `LineIndex::locate` 定位任意行，`from_start`（`392-398`）从 `bom_len` 起。
- `crates/loglayer-core/src/parallel.rs:45-55`：`install` 在已配置线程池时调用 `pool.install(f)`（`52`）；未配置时直接 `f()`（`53`，此时 `par_iter` 使用 rayon 全局池）。`configure_worker_limit`（`10-20`）限定 1..=32 并重建线程池（worker 名 `loglayer-worker-*`）。
- 约束：`SourceFile` 为共享只读引用（`&self`），缓存为 `OnceLock`；并发首次调用必须安全且只初始化一次。不改变 `RELATIVE_TIME_FILTER` 过滤语义、时间解析语义、协议/前端、不新增依赖/功能/版本号；只做最小局部 diff。

### 基线测量（Phase 1，真实执行）

环境：WSL Linux，`/tmp/opencode/large_test.log` 1,311,409,579 字节 / 22,919,353 行 / UTF-8（约每 6 行一个 `YYYY-MM-DD HH:MM:SS` 标准时间戳，也存在 [INFO]/[DEBUG] 等无时间戳行），文件已在页缓存中；CPU Intel Core i5-13400（16 逻辑线程，宿主默认 worker=4），内存 11GiB，`rustc 1.101.0`，release 构建。临时测量程序 `/tmp/opencode/bench_latest`（路径依赖 `crates/loglayer-core`，未修改仓库代码）与临时 Node `/rpc` 驱动 `/tmp/opencode/bench_apply_view.mjs`；Phase 1 结束前清理。

命令：`/tmp/opencode/bench_latest/target/release/bench_latest /tmp/opencode/large_test.log 3`（每轮 `SourceFile::open` 新建冷缓存源）；宿主：`node /tmp/opencode/bench_apply_view.mjs`（`target/release/loglayer`，`open_file` 后 `apply_view` RELATIVE_TIME_FILTER `{anchor:"latest", unit:"hours", value:1, exclude_older:true}`）。

| 指标 | 原始数字 | 说明 |
|:-----|:--------|:-----|
| `SourceFile::open`（含稀疏索引/指纹，页缓存热） | 224.7 / 168.3 / 170.0 / 173.9 ms | 第 0 轮含首次预热波动 |
| `latest_timestamp()` 冷调用（auto 逐行） | 2967.8 / 3311.8 / 3291.6 / 3323.8 ms | 结果 `Some(2026-01-29T20:52:59)`，含 `decode_cow` 与解析每行成本 |
| `latest_timestamp()` 第二次调用（缓存） | 0.0001 ms（4 次） | `OnceLock` 命中，O(1) |
| 同循环 `parse_time_for_filter` 格式对比（round 0，单线程逐行） | auto 3317.6ms（Some）、standard 3211.4ms（Some）、iso 3248.3ms（None）、unix 4501.7ms（None） | 该文件时间戳为标准空格格式，auto 走 standard 分支并返回 `Some(2026-01-29T20:52:59)`；无 `T`/13 位 unix 时间戳故 iso/unix 返回 `None` |
| 核心 `compute_plan_with_summaries_and_progress` RELATIVE latest 冷缓存 | 3793.9 / 3813.2 / 3816.0 ms | 可见行 3,079,156；约等于 `latest_timestamp` 冷扫描 + 逐行相对时间过滤 |
| 宿主 `open_file`（RPC，1.3GB） | 448.3 ms | `target/release/loglayer`，含 mmap/索引/指纹 |
| 宿主 `apply_view` RELATIVE latest 冷（RPC） | 3888.0 ms | 首次冷扫描 `latest_timestamp` |
| 宿主 `apply_view` RELATIVE latest 热（RPC） | 41.4 ms | 第二次同配置命中宿主计划缓存/已缓存 latest |

## Goals / Non-Goals

**Goals:**

- 将 `SourceFile::latest_timestamp()` 冷扫描改为受控并行块扫描，复用 `chunk_ranges_from(0)` 与现有行迭代/解码/`parse_time_for_filter` 语义，在 1.3GB 文件上显著降低 `apply_view` RELATIVE latest 冷延迟。
- 并行与单线程（串行基线）结果逐字段一致（`Option<NaiveDateTime>` 完全相等），覆盖稀疏/密集/缺失/多格式/多编码/CRLF/LF/BOM/空/仅 BOM/超长行/跨 1MiB 块边界。
- 保持 `OnceLock` 缓存行为、并发首次调用线程安全且只初始化一次、`worker=1` 退化顺序等价、同池嵌套 `parallel::install` 安全、增量追加/截断/`cutoff_view`/`reindex_with_encoding`/编码切换/`open_incremental` 既有语义不变。
- 性能验收：1.3GB 并行加速达到可执行门槛，小文件/单块/缺时间戳大文件不显著回退，增量追加只扫后缀（基准 + `#[cfg(test)]` 计数证明），二次调用保持 O(1) 缓存。
- 不改 `RELATIVE_TIME_FILTER` 语义/配置校验/时间解析、不改协议/前端、不新增依赖/功能/版本号；保持简洁（无多余抽象/生产公共测试钩子）。

**Non-Goals:**

- 不新增取消能力或改变 `latest_timestamp` 返回类型（当前无 `CancelToken` 参数，保持现状并明确已知限制）。
- 不改变 `parse_time_for_filter` 的四种格式实现与优先级，不把 `RELATIVE_TIME_FILTER` 改为可配置时间格式（仍固定 auto）。
- 不优化逐行 `relative_matches` 的可见位图计算（后续若需要单独变更）；不优化 `TIME_RANGE_FILTER` 块摘要（已有并行实现）；不引入跨会话磁盘缓存或新数据结构协议。
- 不改 `SourceFile` 的打开/索引/指纹/watch/导出路径，不改前端、RPC 协议与生成类型；不改 `open_validated` 等既有构造路径的字段/行为。

## Decisions

### 1. 并行扫描助手与精确增量起点算法（Q1）

在 `source.rs` 增加私有助手（具体命名 Phase 2 可微调）：

```rust
// 语义：返回 [from_line, line_count) 内所有行的最大 auto 时间戳。
// from_line >= line_count 或空源返回 None。
fn scan_latest_timestamp_from(&self, from_line: u64) -> Option<NaiveDateTime> {
    let ranges = self.chunk_ranges_from(from_line);
    if ranges.is_empty() {
        return None;
    }
    let lb = self.index.line_break;
    let scan_range = |range: &ChunkRange<'_>| -> Option<NaiveDateTime> {
        let mut chunk_max: Option<NaiveDateTime> = None;
        for (idx, bytes) in SourceFile::chunk_iter(range.bytes, range.line_start, lb) {
            if idx < from_line {
                continue; // 必须在 decode_cow 之前跳过，避免块内前缀行的无关解码/解析
            }
            let text = self.decode_cow(bytes);
            if let Some(ts) = crate::time_index::parse_time_for_filter(&text, "auto") {
                if chunk_max.map(|v| ts > v).unwrap_or(true) {
                    chunk_max = Some(ts);
                }
            }
        }
        chunk_max
    };
    if ranges.len() == 1 {
        return scan_range(&ranges[0]);
    }
    crate::parallel::install(|| {
        ranges
            .par_iter()
            .map(scan_range)
            .reduce(|| None, |a, b| match (a, b) {
                (Some(x), Some(y)) => Some(if x > y { x } else { y }),
                (Some(x), None) | (None, Some(x)) => Some(x),
                (None, None) => None,
            })
    })
}
```

精确等价说明与边界：

- **`from_line=0`**：`chunk_ranges_from(0)` 返回全部非空块，`idx < 0` 永假；首块 `line_start=0` 且 `bytes` 从 `bom_len` 起（`LineIndexBuilder::new` 首检查点 `offset=bom_len, line=0`，`source.rs:108-116`），与 `raw_lines()`（`RawLineIter::from_start`，`392-398`）逐行等价；空/仅 BOM 时 `checkpoints` 为空或 `line_count=0`，`chunk_ranges_from` 返回空 → `None`，不 panic。
- **`from_line` 落在块中间**：`chunk_ranges_from` 首块 `line_start < from_line` 且 `bytes` 从块首开始；用 `chunk_iter` 的 `(idx, bytes)` 按逻辑行号过滤 `idx < from_line` 且 `continue` 在 `decode_cow` 之前，既不改变行号也不触发无关行解码/解析。等价于旧实现 `RawLineIter::from_line(&index, data, from_line)`（`409-412` 先定位 `locate` 再顺序迭代）；测试需与旧 `RawLineIter::from_line` 逐行对拍。
- **`from_line >= line_count`（EOF 后/无新行）**：`chunk_ranges_from` 返回空 → 后缀增量 `None`，增量结果保持旧 `latest`；旧实现 `RawLineIter::from_line` 返回 `None` 同样不更新。
- **`touched_last_line` 起点**：旧文件无尾换行时 `start_line = old.line_count()-1`（`saturating_sub(1)`；旧 `line_count>0` 保证非 0 时安全，若为 0 则 `start_line=0` 走全量，旧实现用 `from_start` 同义）；新源索引扩展后该行可能被补全/追加时间字段，`chunk_ranges_from(start_line)` 包含该块并保留整行（`idx == start_line` 被解析），后续新增行也包含；旧文件以换行结尾时 `start_line=old.line_count()`，后缀首块若从更早检查点开始则跳过 `<start_line` 行，只解析新增行（含追加空字节/仅换行产生的空行；空行解析 `None` 保持旧值）。
- **超长行/UTF-16 多字节换行/BOM**：检查点只在换行后生成，块边界始终落在行首；`chunk_iter` 复用 `line_break`（UTF-16 为 2 字节）与 `find_break`，超长行可能横跨 1MiB 但不会在同一行内被切开；BOM 已由首检查点偏移跳过（非首块不含 BOM 字节）；`decode_cow` 与旧实现一致去除行尾 CR。
- **增量缓存组合语义**：`open_incremental` 中唯一扫描/写入点改为（伪码）：

```rust
let mut latest = *old_latest; // old.latest_timestamp.get() 的 &Option<NaiveDateTime>
let start_line = if touched_last_line {
    old.line_count().saturating_sub(1)
} else {
    old.line_count()
};
if let Some(suffix) = source.scan_latest_timestamp_from(start_line) {
    if latest.map(|value| suffix > value).unwrap_or(true) {
        latest = Some(suffix);
    }
}
let _ = source.latest_timestamp.set(latest);
```

  仅当 `old.latest_timestamp.get()` 为 `Some(old_latest)`（包含已初始化结果为 `Some(None)` 的“无时间戳”状态）才进入后缀扫描并 `set`；旧缓存未初始化（`get()` 为 `None`）时**不进入**，新源保持 `OnceLock::new()` 未初始化，绝不提前全量扫描/填充缓存。`latest_timestamp()` 本身仍只通过 `get_or_init` 初始化（并发首次仅一次）；`open_incremental` 在构造完成前单线程已持有新 `source`，`set` 前无并发读取，`OnceLock::set` 返回 `Err` 只会发生在已初始化情况下（此处新源为空缓存，逻辑上首次 set 成功），保留 `let _ =` 不 panic 的既有容错（若未来改变初始化顺序，已初始化时放弃覆盖不会破坏缓存）。
- **截断/重写重建路径**：`open_incremental` 在 `size <= old.size` 返回 `InvalidData`、前缀指纹不匹配返回 `AppendConflict`，由调用方回退 `SourceFile::open` / `open_validated` 等新源（空缓存）；新源 `latest_timestamp()` 全量扫描结果与旧缓存无关。测试直接覆盖 `open_incremental` 拒绝截断/重写 + 重建源结果。
- `latest_timestamp()` 保留 `OnceLock<Option<NaiveDateTime>>::get_or_init`，闭包调用 `self.scan_latest_timestamp_from(0)`；`ranges.len()==1`（小文件/单块）直接顺序扫描避免线程池调度；多块走 `parallel::install`。
- `parse_time_for_filter` 固定 `"auto"`：与 `compile_condition` cutoff 及 `relative_matches` 一致；`RELATIVE_TIME_FILTER` 无 `time_format` 字段。保持原函数不动。

### 2. 替代方案对比

1. **`chunk_ranges_from(from_line)` + `parallel::install` 并行块扫描（采用）**：复用稀疏检查点、`chunk_iter`、受控线程池；每块仅保留一个 `Option<NaiveDateTime>`（约 1300 块可忽略内存），`reduce` 归并，无额外行/字符串缓存；全量与增量共用同一助手；单块/空源走顺序或直接返回。
2. **复用 `time_index` 块摘要/缓存（不采用为主方案）**：摘要缓存键按源 `generation` 存在宿主会话 `TimeSummaryCache`，生命周期/失效属宿主层；`latest_timestamp` 属核心层且需在 `cutoff_view`/`from_memory`/`open_incremental` 等无宿主缓存场景工作；复用会引入多格式/进度/取消摘要与缓存语义耦合，可能改变 `apply_view` 进度阶段与缓存键；不采用。
3. **行首快速预判/仅解析可能含数字行（本轮不做）**：UTF-8/ASCII 可预判 ASCII 数字，但 UTF-16/GBK 的字节不是 ASCII 兼容且 GBK 数字字节可能误判，不能作为唯一路径；且 1.3GB 中仍大量行含数字。保持旧解码/解析调用；后续可单独评估编码感知预判并严格对拍。
4. **顺序 SIMD/bytes 解析（不做）**：`extract_auto_timestamp_fast` 已有字节快速路径；SIMD 需重写多格式/多编码优先级，风险高且单线程仍受限；并行更直接。
5. **打开文件时预计算 latest（不做）**：拖慢所有打开场景并改变进度语义，违背按需付费。
6. **增量后缀并行/顺序**：后缀很小（通常几行~几 KB）时 `ranges.len()==1` 直接顺序扫描，避免线程池调度；后缀很大（跨多块）时复用同一并行 `scan_latest_timestamp_from(start_line)`，语义不变。
7. **与 `time_index` 摘要缓存合用（不做）**：避免冷 `latest_timestamp` 顺带写入不同格式/进度语义的摘要、影响 `TIME_RANGE_FILTER` 缓存观测。

### 3. 嵌套 `parallel::install` 与调用链证据（Q2）

- **当前调用顺序**（见 Context 行号）：`plan.rs:126-153` `compute_plan_with_summaries_and_progress` → `layers.rs:672-681` `compute_base_visible_bitmap_with_summaries_and_progress` → `layers.rs:1070-1093` `compute_base_visible_bitmap_observed` 循环调用 `compile_condition`（`1087`）→ `layers.rs:483-484` `source.latest_timestamp()`；随后才执行 `layers.rs:1143` `crate::parallel::install(|| ranges.par_iter()...)` 与 `plan.rs:163` 搜索位图（其内部 `search.rs`/`layers.rs:1029` 有各自 `parallel::install`）。当前无“在受控池内调用 `latest_timestamp`”的既有调用链；宿主在 `spawn_blocking` 线程（非受控池）进入。
- **Rayon 行为证据**（本机 `rayon-core-1.13.0` 源码）：`ThreadPool::install`（`thread_pool/mod.rs:137-143`）委托 `registry.in_worker`；`registry.in_worker`（`registry.rs:496-514`）：
  - 当前线程不是任何 rayon worker：`in_worker_cold`（`517-540`）把闭包作为注入 job 投递到目标池并阻塞等待。
  - 当前线程是同一 `registry` 的 worker（`id()` 相同，`505-512`）：直接在当前线程执行 `op(&*worker_thread, false)`，**内联执行、不注入、不等待其他 worker**，因此同池嵌套无死锁/饥饿。
  - 当前线程属于不同 pool：`in_worker_cross`（`543-563`）注入目标池并 `current_thread.wait_until(&job.latch)`，等待期间参与当前池工作；若目标池所有 worker 都阻塞等待调用方才可能饥饿，但当前代码无此调用模式。
  - `configure_worker_limit(1)`：目标池仅 1 个 worker。由池外（宿主 `spawn_blocking`）`install` 时单 worker 执行整个 `par_iter`；Rayon `par_iter` 的工作窃取在无其他 worker 时按顺序执行分割任务（即使某次 `join` 在单 worker 上也是直接执行/递归返回，不会等待不存在的线程）。若该唯一 worker 已在同一池内（同池嵌套），内联执行且 `par_iter` 同样在单 worker 上顺序完成。Phase 2 必须用实际测试验证 `worker=1/2/4` 下 `parallel::install(|| source.latest_timestamp())` 与直接调用结果一致且超时/无死锁（不只在 `spawn_blocking` 中测）。
- 不需要引入新的“检测是否在池内”公共 API 或修改 `parallel.rs`；按 Rayon 源码同池嵌套安全。若 Phase 2 测试暴露意外行为，再评估在 `parallel.rs` 增加同池检测并内联顺序执行（需单独评审），本轮设计不预设脆弱线程名判断。
- **测试**：在 `source.rs` 单测中构造多块源，`configure_worker_limit(1/2/4)` 下分别调用 `parallel::install(|| source.latest_timestamp())` 与直接 `source.latest_timestamp()` 对比，并覆盖嵌套层级/并发调用；测试结束恢复原 worker 配置（注意 rayon 全局池重建会影响并行测试，需串行化相关配置测试或用测试锁避免互相干扰）。

### 4. `OnceLock` 并发、panic/重入与取消语义（Q3）

- **并发首次初始化**：`OnceLock::get_or_init` 允许一个线程执行闭包，其余并发首次调用者阻塞等待；闭包只读 `&self`（`index`/`data`/`encoding`）与不可变 mmap 切片，块结果经 `reduce` 汇总，无共享可变状态。初始化完成后所有调用 O(1) 返回缓存。测试：N 个线程 barrier 同时首次调用，结果全部相等；用 `#[cfg(test)]` 仅测试构建的最小扫描行数/初始化计数探针断言总初始化仅执行一次（生产构建零开销；探针用原子并配测试串行锁避免测试间干扰）；`worker=1` 与多 worker 结果一致。
- **panic 语义**：若初始化闭包 panic，`std::sync::OnceLock` 不会保留半初始化值，锁状态释放，后续调用可再次尝试初始化（不会 poison 成永久失败）；但 panic 仍会向首次调用线程传播。并扫描/解析路径无 `unwrap`/`expect`/越界访问，不引入可触发 panic 的新代码；若未来底层解析 panic 属既有行为。
- **重入语义**：初始化闭包不调用 `latest_timestamp()`，也不调用可能间接回调 `latest_timestamp()` 的 API，避免同线程重入 `OnceLock` 自锁；不新增可重入入口。
- **取消语义（有意保持现状）**：`latest_timestamp(&self) -> Option<NaiveDateTime>` 无 `CancelToken`、无错误返回；`compute_plan` 的取消检查在 `plan.rs:134-136` 入口、`154-156` base 之后、以及逐块扫描回调（`layers.rs:1148` 等），冷 `latest_timestamp` 初始化期间不可取消，会占用 worker 直到扫完；被取消的请求随后在 `compute_plan` 的检查点返回 `Cancelled` 并丢弃结果。这与旧实现相同（旧单线程同样不可取消且占单个线程更久），本轮不改公共 API/缓存语义（加取消会导致失败是否缓存、错误返回类型、调用方签名变更，应另立变更）。Spec 明确“当前无取消语义保持”，测试并发/worker=1/结果一致/缓存，不为取消新增参数。

### 5. 性能验收口径与回归（Q4）

- **冷 `latest_timestamp()`（1.3GB `/tmp/opencode/large_test.log`，同环境同页缓存热，release）**：
  - Phase 2 在同一二进制/同一轮次测 `worker=1/4/16`（`configure_worker_limit`，每配置多次取中位数；同时保留 Phase 1 旧基线 2967–3324ms 对照）。
  - 可执行目标：`worker=4` 冷调用中位数相对 Phase 1 旧基线 ≥2.0× 加速（即 ≤约 1660ms，目标 1200–1500ms）；`worker=16` ≥3.0×（即 ≤约 1100ms，目标 700–1000ms）；`worker=1` 结果正确、相对旧基线不回退超过噪声（≤ +10% 或绝对 +150ms，取较小者；考虑多块顺序扫描无额外解码/解析，应接近基线）。若实测未达标需在 design 记录原因（页缓存/内存带宽/解析占比）并说明是否继续优化，不得伪造数字。
  - `compute_plan_with_summaries_and_progress` RELATIVE latest 冷/热：冷应随 `latest_timestamp` 同步下降（Phase 1 冷 3794–3816ms）；热（latest 已缓存）仍执行逐行相对时间过滤，记录值与 Phase 1 对照不显著回退。宿主 `apply_view` RELATIVE latest 冷/热通过临时 Node `/rpc` 驱动复测（Phase 1 冷 3888ms/热 41.4ms，热含宿主计划缓存；记录口径）。
- **缓存 O(1)**：同源第二次及后续调用必须命中 `OnceLock`（测试通过行为/计数探针验证不重复扫描；基准记录 `cached≈0ms`）。
- **小文件/单块/无时间戳回归**：
  - 基准/测试覆盖 256KB、4MB、空文件、仅 BOM、全行无时间戳的大文件（如 4MB/多块均解析失败），比较 `worker=1` 新实现与旧单线程参考（测试内顺序 reference 或 Phase 1 小样例基线），要求在测量噪声内（≤10% 或 ≤+5ms 取较小者作指导；单测不写硬耗时断言，改为基准记录 + 结构断言：`ranges.len()==1` 直接顺序、多块 `parallel::install` 不改变每行解析逻辑/分配）。空/仅 BOM 直接返回 `None` 无扫描。
  - 缺时间戳文件每行仍逐行 `decode_cow` + `parse_time_for_filter("auto")`，与旧实现相同；不做会改变语义的解析跳过；可以后续另行验证“行首 ASCII 数字预判”但本轮不改 `parse_time_for_filter`/`extract_auto_timestamp_fast`（任何匹配位置/空白/数字前缀规则必须完全等价，当前保持原函数）。
- **每块复用/分配**：每块仅维护一个 `Option<NaiveDateTime>` 的 `chunk_max`，不缓存 `matched` 行/字符串列表；`decode_cow` 对 UTF-8 有效行返回借用（无分配），GBK/UTF-16 才按需分配，与旧实现相同；`chunk_iter` 直接借用块字节切片，无整块复制。`parse_time_for_filter` 每次调用只返回一个 `Option<NaiveDateTime>`，不做额外正则缓存（除非既有静态 regex），不新增每行分配。
- **增量只扫后缀证明**：除行为对拍外，Phase 2 在 `source.rs` 扫描助手内加 `#[cfg(test)]` 最小行计数探针（测试构建仅统计被实际 `decode_cow`/解析的行数，生产构建零开销；测试串行锁隔离全局计数），断言 `open_incremental` 且旧缓存已初始化时 `latest_timestamp()` 扫描行数约为 `new.line_count() - start_line`（touched 场景含最后一行），远小于全文件行数；再用完整参考扫描对比结果，证明未全量重扫且未漏行。

### 6. 既有语义保持清单与范围边界（Q5）

- **只做最小局部 diff**：仅改 `crates/loglayer-core/src/source.rs` 中 `latest_timestamp` 与 `open_incremental` 的内部实现（及私有扫描助手、`#[cfg(test)]` 测试/探针）；不改 `SourceFile` 公共方法签名/字段（`latest_timestamp` 仍 `pub fn ... -> Option<NaiveDateTime>`，字段仍私有 `OnceLock<Option<NaiveDateTime>>`）、不新增序列化、不改 `SourceFile` 其他方法公开行为、不改 `time_index.rs`/`layers.rs`/`plan.rs`/`parallel.rs` 逻辑（除非后续发现必须，须先修订设计）、不改协议/前端/依赖/版本号。
- **不触碰已有未提交改动**：第 1/2/3 轮未提交的 `crates/loglayer-core/src/{source,compressed,parallel,stats,text_validation}.rs`、`crates/loglayer-local/src/{host,state}.rs`、`docs/BENCHMARKS.md`、`openspec/changes/archive/2026-12-31-*`、`openspec/specs/{workspace-search,layer-stats-performance,open-validation-index}/spec.md` 中已有改动不得回滚/覆盖/格式化；`source.rs` 仅做本轮局部 diff，不改既有改动行；不 touch `access.rs`/`rpc.rs`/其它 OpenSpec 变更；不 commit、不升版本、不 archive。`docs/BENCHMARKS.md` 仅追加本轮小节（保留既有内容）。
- **构造函数缓存确认**：已逐处读取代码确认：
  - `open_validated` 快路径 `source.rs:750-771` 显式 `latest_timestamp: OnceLock::new()`（`768`）；非法/回退路径调用 `Self::open`（`773`/`811`），`open` 在 `872` 为空缓存；`full` 回退路径同样走 `Self::open`。
  - `open`（`857-874`，空缓存在 `872`）、`from_memory`（`897-911`，`909`）、`cutoff_view`（`926-940`，`938`）、`reindex_with_encoding`（`998` 重置）均确认。
- **其他语义**：`cutoff_view` 独立空缓存；截断重建走新源空缓存；`from_memory`/空文件/仅 BOM 结果一致；`parse_time_for_filter` 四模式不变、`latest_timestamp` 固定 `"auto"`；`RELATIVE_TIME_FILTER` 配置校验/cutoff/`exclude_older`/`anchor=now`/非法 no-op 不变；`can_extend_plan_append` 对 `RELATIVE_TIME_FILTER` 仍 false；协议/前端不变。

## Risks / Trade-offs

- **并行读 mmap 的局部性与线程数**：分块并行按字节范围访问同一 mmap，Rayon 只读访问 `&SourceFile`；1.3GB 页缓存热时收益来自 CPU 解析并行度，冷盘时受 I/O 带宽限制。无新增大缓冲区，风险低。
- **同池嵌套/跨池调用**：同池嵌套已由 Rayon `in_worker` 源码证明内联，仍以 worker=1/2/4 嵌套单测验证；不同池跨池等待若目标池全阻塞存在理论饥饿，但当前代码无此调用模式；不引入检测线程名的脆弱逻辑。
- **`OnceLock` 初始化阻塞与不可取消**：并发首次调用者等待唯一初始化者；取消请求不会中断冷扫描（占用 worker 直到完成），这是现状保持，已记录为已知限制；后续可另立变更加取消 API。
- **小文件/单块开销**：`ranges.len()==1` 直接顺序扫描；空/仅 BOM 不扫描；worker=1 多块按 Rayon 单线程展开，结果与旧串行一致；基准记录 ≤10% 回退检查。
- **测试脆弱性**：不对绝对耗时写硬断言；性能验收采用基准原始数字记录 + 可执行目标对照，行为测试使用结果相等/缓存命中/并发/计数/worker=1 对拍等确定性断言；`configure_worker_limit` 全局状态测试需串行化。
- **对抗式复核**：
  - “分块 `chunk_iter` 与 `raw_lines` 是否逐行等价？”——`chunk_ranges_from` 按同一检查点切分，`chunk_iter` 复用同一 `RawLineIter`/`find_break`，BOM 偏移由首检查点 `offset=bom_len` 处理；覆盖 BOM、CRLF、UTF-16 双字节换行、末尾无换行、空行、超长行、跨 1MiB 边界对拍。
  - “`from_line` 落在块中间/EOF 后是否重复/漏行？”——按 `idx < from_line` 在解码前跳过；`from_line >= line_count` 返回空；覆盖 touched last line、非 touched、追加空字节/仅换行、最后一行改写。
  - “增量缓存 `Some(None)` vs 未初始化是否混淆？”——使用 `old.latest_timestamp.get()` 返回 `Option<&Option<NaiveDateTime>>`：`Some(&None)` 表示已初始化且旧文件无时间戳，应扫描后缀再 `set(Some(ts))`；`None` 表示未初始化，不扫描不 `set`；测试分别覆盖。
  - “并发首次是否重复扫描/竞争？”——`OnceLock::get_or_init` 唯一初始化；只读共享 + `reduce`；并发 barrier 测试 + `#[cfg(test)]` 计数证明仅一次；`worker=1` 一致。
  - “是否遗漏 `RELATIVE_TIME_FILTER` 分支？”——`exclude_older=false` 在 `478-481` 提前返回无需 latest；非法配置提前返回；`anchor=now` 走系统时间；date overflow `checked_sub_signed` 返回 None no-op；均不改变。
  - “缓存是否被助手绕过？”——全部构造路径仍显式 `OnceLock::new()`（含 `open_validated:768`）；`open_incremental` 唯一 `set` 点保留；`cutoff_view`/`reindex_with_encoding` 不共享缓存；逐项测试。
