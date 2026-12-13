# Design

## Context

参见 `proposal.md` 的 Why。当前事实约束：

- 主时间图层 `TIME_RANGE` 使用显式 `pattern` + `format`，是前端时间范围表单对应的实现；`TIME_RANGE_FILTER`（自动检测格式）与 `RELATIVE_TIME_FILTER` 也已注册但当前前端未直接暴露。
- `PipelineWorker` 对 logic 层逐行调用 `process_line` / `filter_line`，时间层每行执行一次正则 + `datetime.strptime`；1.3GB 实测约 5.9–8.2µs/行。
- `LogSession` 持有 `mmap`、`line_offsets`、`read_bytes` 与文件大小；`PipelineWorker` 目前只拿到 `file_path`，不持有行偏移。
- 过滤结果缓存按 `(file_hash, layers_hash)` 持久化；相同时间配置二次同步已可命中。不同 start/end 会生成新的 layers_hash，需要重新计算。
- 增量 watch 使用 `BoundedInput` 只分析追加片段，并把分片行号平移到全局行号。

## Goals / Non-Goals

**Goals:**

- 内置常见格式的解析成本降到 `fromisoformat` / 手工字段解析量级，且与旧语义逐行一致。
- 建立**精确**的块级时间索引：有序、乱序、缺失时间戳都能得到与全量参考扫描一致的结果，不依赖采样假设。
- 首次 1.3GB 稠密时间戳日志时间过滤相对现状 ≥4x（参考环境 117.3s → ≤30s）；同会话命中 ≤1% 行的重复查询 <1s，更大范围复用索引、耗时随候选行数增长。
- 与现有 native/logic 图层、搜索、增量 watch 正确组合。
- 不改变 REST/WS 载荷、前端表单和 `visible_indices` 格式。

**Non-Goals:**

- 不引入 Wasm/Rust 或原生扩展。
- 不做通用 logic 层“一次扫描 + 全局 bitset”重构；预过滤接口只为需要且能精确表达的内置层服务。
- 不新增 SQLite 表或持久化时间索引；时间索引是会话级内存结构。
- 不优化非时间类 logic 层（Replace/Range 等）的逐行成本。
- 不改变自动检测格式图层“逐行尝试多种格式”的既有语义。

## Decisions

### D1：格式分派的快速解析器，不新增依赖

新增一个时间解析模块，按 `(pattern, format)` 选择解析策略：

| 格式 | 策略 |
|:--|:--|
| `%Y-%m-%d %H:%M:%S`、`%Y-%m-%dT%H:%M:%S`、带 `.%f` / `Z` / 偏移 | `datetime.fromisoformat`；为 Python 3.10 把尾部 `Z` 归一化为 `+00:00`，log4j 的 `,` 归一化为 `.` |
| `%m/%d/%Y %H:%M:%S` | 固定位置切片 + `datetime(...)` 构造 |
| `%H:%M:%S` | `datetime.time.fromisoformat` 或手工时分秒比较 |
| Unix 秒/毫秒 | 数值比较，必要时才 `fromtimestamp` |
| 其它自定义 `format` | `datetime.strptime` + 有界 `lru_cache`（按 `(format, ts_str)`，默认 4096） |

理由：实测 `strptime` 4.2µs vs `fromisoformat` 0.11µs；日志时间戳常以秒级重复，LRU 对自定义格式也能显著降本。考虑过的替代方案：引入 `dateutil`（新增依赖，收益不足）；继续只用 `strptime`（不满足目标）；Wasm（已评估，P0 不做）。

一致性规则：快速解析与旧解析对同一输入必须返回等价的可比较时间；任何异常/无法解析都必须走原来的“排除该行”语义，不得把解析失败变成可见。时区感知与 naive 时间混用时按旧代码的异常处理路径排除该行。

`RelativeTimeFilterLayer` 顺带把 `re.search(pattern, line)` 改为预编译正则，并复用同一解析器；它属于自动检测家族，不进入索引快路径。

### D2：精确块级时间索引（zone map），不做采样假设

`TimeRangeIndex` 以固定块大小（默认 1024 行）记录：

- 每块解析出的 `min_ts`、`max_ts`（统一为可比较的整数，例如 epoch 微秒或 `YYYYMMDDHHMMSSffffff`）；
- 每块成功解析行数 `parsed` 与缺失/无法解析行数 `missing`；
- 全局标志 `sorted`（所有成功解析的时间戳按文件顺序非递减）。

构建：对文件做一次线性扫描，逐行读取并按固定 `(pattern, format)` 解析，统计块信息。内存为 `O(行数 / 1024)`：1.3GB / 2291 万行约 2.2 万块，<1MB。

查询：

- 先用块 `min_ts`/`max_ts` 与 `[start, end]` 求交，得到候选块；与范围不相交的块直接跳过。
- 对候选块逐行解析并做精确比较，产出精确可见物理行号集合。
- `sorted` 为真时可在块数组上二分定位首个/末个候选块（省掉块级线性扫描），但**正确性不依赖** `sorted`；乱序日志同样通过块 min/max 剪枝。
- 若图层语义是“缺失时间戳也保留”（自动检测图层的 `exclude_outside_range=False`），则任何 `missing > 0` 的块都加入候选，并在逐行检查时保留无法解析的行；这样与参考扫描一致。
- 时间戳缺失的块若无保留语义，直接跳过（不会产生可见行）。

为什么不做“采样判断有序 + 直接二分文件”：合并日志/多线程日志可能局部乱序，采样会漏检并返回错误结果；本设计选择精确 zone map，用一次全量扫描换取确定性正确性。为什么不做逐行时间戳数组：1.3GB 需要约 183MB（int64），而块索引 <1MB，剪枝效果已足够。

索引只对**显式固定 `(pattern, format)`** 的图层启用。自动检测格式图层可能逐行匹配不同格式，索引会破坏“逐行尝试”语义，因此它只使用 D1 的快速逐行解析，不建索引；这覆盖前端当前使用的主时间图层。

### D3：图层预过滤协议，在图层原位置生效

在 `FilterLayer` 增加可选方法（默认返回 `None`，不影响现有插件）：

```
build_prefilter(reader: LineReader, cancel, progress) -> PrefilterResult | None
```

`PrefilterResult` 包含该图层的**精确**可见物理行号数组。`PipelineWorker` 的处理方式：

1. 在构建 rg 命令链之前，收集所有实现预过滤的图层并计算结果；结果挂在本次 worker 内。
2. 若过滤层只有该预过滤层、没有 native 层、没有其它 logic 层，且搜索匹配已单独计算，则直接输出其可见集，跳过 rg 的全量 match-all 与逐行回调。
3. 否则仍按原顺序处理 rg 输出行；到达预过滤图层时，用预计算集合做 O(1) 成员判断（rg 输出升序，可用推进指针/连续区间判断），不调用该层的 `process_line`/`filter_line`。其它图层仍按原顺序和原语义执行：
   - 预过滤层之前的图层看到全部候选行（与原来一致）；
   - 预过滤层失败时按原逻辑 break，之后图层不执行；
   - `RangeLayer` 等依赖调用顺序的图层语义不变。
4. 增量 watch 的 `bounded_input`/`line_base` 路径不传 `LineReader`，不启用预过滤，回退到 D1 的快速逐行解析。

为什么不做“全局 base set 先过滤所有行”：图层有顺序，且 `RangeLayer` 一类图层依赖逐行计数；把预过滤结果作为全局交集会改变其它图层的输入集合。按图层原位置做成员判断才能保持语义。考虑过的替代方案：在 `FileBridge` 里特判时间层（耦合、难组合）；给 PipelineWorker 传 offsets 并在 worker 内直接扫描（可行，本设计即此方向，但通过通用可选协议表达）。

`LineReader` 由 `FileBridge` 从 session 构造：行偏移 + `read_bytes` + 文件大小；读取整行（与 rg 输出语义一致，不做 10KB 截断），UTF-8 `errors="ignore"` 解码，去掉行尾换行。取消检查与进度回调沿用 worker 的 `is_cancelled`/`progress`。

### D4：会话级索引缓存与失效

- `LogSession` 增加 `time_index_cache`（小型 dict/LRU，key = `(pattern, format)`），跨 `sync_layers` 复用；layer 实例每次 sync 会重建，索引不能挂在 layer 上。
- 失效：
  - 文件内容变化（watch 追加/替换）→ 清空缓存，下一次全量查询重建；增量片段按 D3 回退。
  - 文件关闭 → 随 session 释放。
  - `pattern`/`format` 变化 → key 不同，自然不复用；缓存限制少量条目，避免无界增长。
- 相同配置的二次查询继续走既有 `(file_hash, layers_hash)` 持久化过滤缓存，不需要重建索引。
- 索引构建在 pipeline worker 线程内完成，不改 HTTP 请求线程；进度通过现有 `operationProgress` 信号上报（每 N 行/每 N 块）。

### D5：修复自动检测格式图层的配置绑定

`TimeRangeFilterLayer.__init__` 在 `super().__init__(config)` 之后把 `start_time`/`end_time` 赋为 `None`，随后解析配置时读到的已是 `None`。改为内部字段 `_start_bound`/`_end_bound` 保存解析后的边界，`start_time`/`end_time` 保留配置字符串；`get_time_range`/`set_time_range` 读写内部边界。这样不改变现有属性/方法的外部行为，同时让配置真正生效。

### D6：可观测与回滚开关

- `LOGLAYER_TIMING=1` 时输出 `time_index.build_ms`、`time_prefilter.scan_ms`、命中块数/总块数，便于解释“为什么快/慢”。
- 提供 `LOGLAYER_DISABLE_TIME_INDEX=1` 诊断开关：跳过索引与预过滤，仅使用 D1 快速逐行解析。用于线上出现语义疑点时快速降级，仍比旧 `strptime` 路径快。
- 不改变 `/api/diagnostics` 的既有字段；新增计时先走日志，后续如需再并入 diagnostics。

## Risks / Trade-offs

- **首次查询仍需全量扫描（参考环境约 25–30s，约 4x 改善）** → 进度信号 + 二次查询复用；10x 目标（≤12s）超出纯 Python 精确索引的能力，留给 P1 的 native/Wasm 或“日志按时间有序”的显式快速路径。P0 的边界是 ≥4x + 精确性，不承诺 10x。
- **解析 parity 边界（时区、DST、非法日期）** → 对每种内置格式做新旧解析逐行对照测试；异常路径统一收敛为“不可解析”。
- **块索引依赖固定格式** → 自动检测格式图层不启用索引；在文档/测试中明确该边界，避免误以为所有时间层都享受索引。
- **图层顺序/副作用被改变** → 预过滤按图层原位置生效；新增测试覆盖时间层位于其它 logic 层之前/之后的组合，以及 `RangeLayer` 计数语义。
- **watch 追加的陈旧索引** → 内容变化即清空缓存；增量片段走快速逐行；集成测试覆盖追加范围内/外。
- **内存与块大小权衡** → 1024 行/块；1.3GB 日志 <1MB 索引；如需更细剪枝可调常量，不改变接口。
- **`LOGLAYER_DISABLE_TIME_INDEX` 长期存在造成分叉** → 定位为诊断降级开关，默认关闭，不作为产品配置。

## Migration Plan

- 纯后端增量变更，无数据迁移、无 API 变更；前端无需发版。
- 上线后先跑单测 + 1.3GB 手动基准，记录 `docs/BENCHMARKS.md` 前后数据。
- 如遇语义问题：设置 `LOGLAYER_DISABLE_TIME_INDEX=1` 降级到快速逐行解析；确认问题后可安全回滚代码（无持久化状态）。
