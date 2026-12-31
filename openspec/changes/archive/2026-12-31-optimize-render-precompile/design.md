## Context

现状（`crates/loglayer-core/src/render.rs`、`crates/loglayer-core/src/layers.rs`、`crates/loglayer-local/src/display_view.rs`/`state.rs`/`export_view.rs`）：

- `render.rs::text_matcher(config)`（约 L175）每次调用都执行 `RegexBuilder::new(...).build()`；`render_highlight`/`render_rowtint` 每行调用一次 `text_matcher`，`render_highlight` 每次重新拼样式 token；`render_level`（约 L311）每行从 `config.levels` 重新分配 `Vec<String>`、对每个级别 `regex::escape` + `RegexBuilder` 编译并拼 token；`render_json_structured`（约 L355）每行先 `trim`/`starts_with('{')` + `serde_json::from_str::<Value>`，再 `Regex::new` 编译固定 token 正则；`render_json_field_highlight`（约 L419）每行重新解析字段/操作符/值/`ignoreCase`/编译 regex/解析阈值，再 `serde_json::from_str` 并取值比较；`render_line_content`（约 L545）逐行遍历图层并在 `json_lines=true` 时额外调用一次 `render_json_structured`（即使没有显式图层也自动逐行编译正则+解析 JSON）。
- `layers.rs::CompiledTransform::compile`（约 L920）编译 TRANSFORM/REPLACE 的正则与规范化替换模板（含整词包装与组位移）；`transform_content`（约 L1267）对每一行遍历全部图层重新调用 `CompiledTransform::compile`，导致每行重新编译 regex 并重新执行 `normalize_replacement`。`compute_base_visible_bitmap_observed`/有序管线在每次 `compute_plan` 时只在图层循环中编译一次，不在逐行热路径，本轮重点在显示渲染路径。
- 调用热路径：
  - `crates/loglayer-local/src/display_view.rs::Session::read_display_rows`（主视图滚动/首屏，前端一次预取约 730–740 行）：`source.read_physical_window` 批量解码 → `format_view_line(&raw, &self.layers, RENDER_LINE_MAX_BYTES, true)`（`clean_and_truncate_line` + `transform_content`）→ `rendered_display_parts` → `render_line_content(physical, text, &self.render_layers, self.json_info.is_json_lines)`，最后映射为协议 `RenderSegment`/`RowStyleTokens`。
  - `state.rs::Session::read_visible_lines`/`rendered_line_json`、`read_lines_by_indices`、`search_results_page`（经 `view_line_text`/`format_view_line` + `render_line_content`）。
  - `export_view.rs::ExportSnapshot::rows_window`（经 `format_view_line`/`view_line_text`），`render.rs::render_visible_rows`（core 公共窗口渲染 API）。
- 当前所有渲染/过滤/变换/搜索/导出的语义约束：HIGHLIGHT/ROWTINT/LEVEL/JSON_STRUCTURED/JSON_FIELD_HIGHLIGHT 按图层顺序执行、`merge_row_style` 后层非空通道覆盖、segments 直接按层顺序 `extend`（不排序/不合并重叠嵌套）；`json_lines=true` 在显式图层之后追加一次自动 `JSON_STRUCTURED`；TRANSFORM/REPLACE（含 `regex`/`caseSensitive`/`wholeWord`、捕获组、命名组、`$$` 转义、非法模板整体 no-op、`demo.basics:anonymize`）按图层顺序逐行应用；`format_view_line` 先 `clean_and_truncate_line`（移除 CR、行内 LF 转空格、按 UTF-8 边界截断到 10000 字节并追加 `... [truncated]`）再应用变换，渲染段偏移基于变换后文本；`view_line_text` 对短预览使用 200 字节且不追加截断标记，但仍应用变换（`transform_content` 对内容无长度截断）。
- 约束：只做性能优化，不新增功能、不升版本、不发布、不归档；不改 RPC 协议/生成类型/前端/字段序列化；不新增依赖；不触碰工作区第 1–5 轮既有未提交改动（`source.rs`/`compressed.rs`/`parallel.rs`/`stats.rs`/`text_validation.rs`/`encoding.rs`/`host.rs`/`state.rs`/`docs/BENCHMARKS.md`/已有 OpenSpec 归档与 specs）、`access.rs`/`rpc.rs`；实现时对 `host.rs`/`state.rs` 等已有改动文件只做最小局部 diff，不格式化/覆盖既有改动。

### 基线测量（Phase 1，真实执行，临时程序/fixture 已清理）

环境：WSL2 Linux（`6.6.87.2-microsoft-standard-WSL2`），CPU Intel Core i5-13400（16 逻辑线程/8 核），内存 11GiB，`rustc 1.101.0`/`cargo 1.101.0`，release 构建；`/tmp/opencode/large_test.log` 1,311,409,579 字节 / 22,919,353 行（UTF-8，混合简单日志行）。临时基准项目 `/tmp/opencode/render_bench`（独立 Cargo 包，path 依赖 `loglayer-core`；`cargo build --release --offline`；Phase 1 结束已删除）测量当前未修改仓库代码；全部耗时取多轮中位数，另用计数 `GlobalAlloc` 统计单行分配次数/字节数（仅计数，不改变被测代码）。原始输出保存在 `/tmp/opencode/render_bench/baseline1.txt`/`baseline2.txt`（临时，已清理）。

Fixture：

- 真实行窗口：用 `SourceFile::read_physical_window(1_000_000, 730)` 从 1.3GB 文件取 730 条真实行并 `clean_and_truncate_line(..., 10_000, true)`，平均 54.5 字节/行。
- JSONL fixture：730 条合成 JSON 对象行（字段 `ts`/`level`/`message`/`count`/`ok`/`user{id,name}`，每 5 行 1 条 `ERROR`，其余 `INFO`），平均 156.7 字节/行；同时写入 730 行 `/tmp/opencode/render_bench/jsonl_730.log` 供宿主基准。
- 样本行：真实 `[FATAL] System shutdown initiated by kernel. Panic code: 0xf4240`；JSON `{"ts":"2026-01-29T20:52:00Z","level":"ERROR","message":"Database connection failed for user_id=0","count":0,"ok":true,"user":{"id":0,"name":"user0"}}`。

**A. `render_line_content` 逐行路径（730 行，5 轮中位数；`baseline1` 无计数分配器开销）**

| 场景（图层配置） | 730 行中位数 (ms) | 每行 (µs) | 5 轮原始值 (ms) |
|:-----|-----:|-----:|:-----|
| HIGHLIGHT 字面量 `ERROR`（默认忽略大小写） | 24.825 | 34.01 | 24.823 / 25.041 / 24.825 / 24.825 / 24.728 |
| HIGHLIGHT regex `ERROR\|FATAL` | 45.632 | 62.51 | 45.632 / 45.518 / 45.094 / 46.447 / 46.016 |
| HIGHLIGHT wholeWord `ERROR`（非 regex） | 25.060 | 34.33 | 25.226 / 25.060 / 24.911 / 24.613 / 25.255 |
| HIGHLIGHT regex+wholeWord `foo\|foobar` | 724.305 | 992.20 | 722.089 / 722.904 / 724.305 / 728.223 / 738.388 |
| ROWTINT `ERROR` | 23.874 | 32.70 | 23.874 / 23.975 / 24.104 / 23.760 / 23.721 |
| LEVEL 默认 6 级 | 135.497 | 185.61 | 135.497 / 136.631 / 135.007 / 134.952 / 139.328 |
| LEVEL 配置 3 级（ERROR/WARN/FATAL） | 66.697 | 91.37 | 67.588 / 66.697 / 66.434 / 67.085 / 66.553 |
| JSON_STRUCTURED 显式（JSONL 行） | 125.570 | 172.01 | 125.752 / 124.650 / 125.570 / 125.887 / 125.461 |
| `json_lines=true` 自动结构化（无图层，JSONL 行） | 125.139 | 171.42 | 125.139 / 124.732 / 125.236 / 124.877 / 126.150 |
| JSON_FIELD_HIGHLIGHT equals（JSONL 行） | 0.535 | 0.73 | 0.540 / 0.535 / 0.581 / 0.529 / 0.530 |
| JSON_FIELD_HIGHLIGHT contains | 0.560 | 0.77 | 0.580 / 0.557 / 0.568 / 0.560 / 0.560 |
| JSON_FIELD_HIGHLIGHT regex（JSONL 行） | 26.203 | 35.89 | 26.551 / 26.203 / 26.209 / 26.052 / 26.036 |
| JSON_FIELD_HIGHLIGHT gt | 0.581 | 0.80 | 0.581 / 0.583 / 0.578 / 0.574 / 0.620 |
| JSON_STRUCTURED + JSON_FIELD equals | 126.337 | 173.06 | 126.535 / 126.264 / 126.716 / 126.337 / 125.794 |
| 组合 5 层（HIGHLIGHT+LEVEL+ROWTINT+JSON_STRUCTURED+JSON_FIELD） | 184.176 | 252.30 | 184.476 / 184.176 / 189.582 / 183.622 / 183.342 |

100 行窗口（7 轮中位数，`baseline1`）：HIGHLIGHT 字面量 3.281ms、regex 5.642ms、LEVEL 默认 18.624ms、JSON_STRUCTURED 17.594ms、JSONL 自动 17.057ms、JSON_FIELD regex 3.538ms、JSON_FIELD equals 0.074ms、组合 25.225ms；`baseline2`（带计数分配器）同口径略高（如 LEVEL 19.735ms、JSONL 18.651ms），趋势一致。

**B. `transform_content` + `clean_and_truncate_line`（730 条真实行，5 轮中位数）**

| 场景 | 中位数 (ms) | 每行 (µs) | 5 轮原始值 (ms) |
|:-----|-----:|-----:|:-----|
| TRANSFORM 字面量 `user_id=`→`uid=` | 54.051 | 74.04 | 54.051 / 53.738 / 53.803 / 54.824 / 54.138 |
| TRANSFORM regex 捕获组 `user_id=(\d+)`→`uid=$1` | 73.909 | 101.25 | 74.630 / 73.125 / 74.462 / 73.909 / 73.717 |
| TRANSFORM regex+wholeWord `ERROR\|FATAL`→`LVL` | 827.687 | 1133.82 | 825.408 / 836.212 / 827.420 / 830.809 / 827.687 |
| REPLACE 字面量 `Database`→`DB` | 57.760 | 79.12 | 57.556 / 57.840 / 57.476 / 57.760 / 57.896 |
| TRANSFORM+REPLACE 组合（regex 捕获 + 字面量） | 143.649 | 196.78 | 143.943 / 143.480 / 143.649 / 145.052 / 143.132 |

完整视图路径（`clean_and_truncate_line` → `transform_content` → `render_line_content`，730 行，5 轮中位数）：无图层 0.026ms（0.04µs/行）；HIGHLIGHT 字面量 24.047ms；LEVEL 默认 136.781ms；TRANSFORM 字面量 53.621ms；TRANSFORM regex 捕获 74.062ms；JSONL 自动（无图层）127.648ms；JSONL+HIGHLIGHT 168.249ms；JSONL+JSON_FIELD equals 0.560ms。

**C. 宿主完整 RPC `read_display_rows`（`target/release/loglayer --no-browser --port 12377`，临时 Node 全局 WebSocket 驱动，`open_file` 330.2ms；`apply_view` 后对 `startRow=500000` 读 100/730 行各 5 轮取中位数；JSONL 读 `startRow=0`）**

| 场景 | 100 行中位数 (ms) | 100 行原始值 (ms) | 730 行中位数 (ms) | 730 行原始值 (ms) |
|:-----|-----:|:-----|-----:|:-----|
| 无图层 | 0.63 | 1.12 / 0.68 / 0.57 / 0.62 / 0.63 | 1.76 | 1.76 / 1.86 / 1.71 / 1.68 / 1.81 |
| HIGHLIGHT 字面量 | 5.23 | 14.38 / 5.09 / 5.37 / 5.23 / 5.23 | 32.81 | 33.24 / 32.65 / 32.67 / 32.90 / 32.81 |
| LEVEL 默认 6 级 | 29.10 | 33.44 / 29.54 / 29.08 / 29.10 / 28.34 | 204.82 | 209.08 / 205.87 / 204.64 / 204.24 / 204.82 |
| TRANSFORM 字面量 | 9.04 | 10.15 / 9.55 / 8.70 / 9.04 / 8.70 | 58.96 | 58.96 / 59.38 / 58.67 / 58.34 / 59.52 |
| JSONL 自动（无图层） | 19.49 | 19.79 / 19.36 / 19.42 / 19.49 / 20.33 | 139.68 | 138.18 / 140.56 / 139.68 / 139.92 / 137.72 |
| JSONL+HIGHLIGHT | 25.34 | 25.41 / 25.14 / 25.34 / 25.44 / 24.92 | 181.12 | 181.21 / 181.12 / 182.77 / 179.56 / 180.96 |

**D. 成本分解微基准（1,000 次调用，release，`baseline1`）**

| 分解项 | 每次耗时 | 说明/占比 |
|:-----|-----:|:-----|
| HIGHLIGHT 字面量 `RegexBuilder::build` + 匹配 | 32.53µs | 对应每行 34.01µs 的约 96% |
| HIGHLIGHT 字面量预编译后 `find_iter` | 0.03µs | 编译是绝对主导 |
| HIGHLIGHT regex+wholeWord 基础正则 + 整词包装编译 | 1123.69µs | 对应该场景每行 992µs（包装正则编译极重） |
| LEVEL(6) 每行编译 6 个正则 + 匹配 | 189.26µs | 对应该场景每行 185.61µs（约 99.9%） |
| LEVEL(6) 预编译后仅 `find_iter` | 0.16µs | 编译成本可完全消除 |
| JSON_STRUCTURED token 正则编译 + `find_iter` | 140.02µs | 对应该场景每行 172.01µs（编译约 81%） |
| JSON_STRUCTURED 预编译后仅 `find_iter` | 0.29µs | 编译主导 |
| `serde_json::from_str::<Value>`（单条 156B JSON 行） | 0.62µs | 从 JSON 成本很小，单次解析占比低 |
| JSON_FIELD regex 编译 + 匹配 | 35.24µs | 对应该场景每行 35.89µs（约 98%） |
| TRANSFORM 字面量编译 + `replace_all` | 74.43µs | 对应该场景每行 74.04µs |
| TRANSFORM 字面量预编译后 `replace_all` | 0.03µs | 编译主导 |
| TRANSFORM regex 编译 + `replace_all` | 99.51µs | 对应该场景每行 101.25µs |
| TRANSFORM regex 预编译后 `replace_all` | 0.05µs | 编译主导 |
| TRANSFORM regex+wholeWord 编译对 | 1144.57µs | 对应该场景每行 1133.82µs |
| `clean_and_truncate_line` | 0.04µs | 无图层路径本身已 <1µs/行 |

单行分配计数（计数 `GlobalAlloc`，100 次平均；`render_line_content` 单行真实/JSON 样本）：无图层 0 allocs/0B；HIGHLIGHT 字面量 543 allocs/79,597B；HIGHLIGHT regex 935/137,822B；HIGHLIGHT regex+wholeWord 6,743/4,028,837B；ROWTINT 542/79,573B；LEVEL 默认 2,893/456,552B；JSON_STRUCTURED 1,506/1,017,562B；`json_lines` 自动 1,506/1,017,562B；JSON_FIELD equals 22/1,737B；JSON_FIELD regex 505/427,051B；TRANSFORM 字面量 1,143/489,541B；TRANSFORM regex 捕获 1,385/711,516B。分配也主要集中在逐行正则编译（预编译计划后只剩 segments/临时字符串/JSON 解析等必要分配）。

### 优化目标与验收矩阵（Phase 2 同机同轮旧/新复测）

基于上述分解，预编译计划后逐行仅剩匹配/解析/构造 segments；本轮**不做** JSON 解析复用（见 Non-Goals 与 Decision 2 的明确禁止项），JSON 层每行仍按旧实现各自解析（`from_str` 单条约 0.62µs，相对已消除的 140µs/行正则编译可忽略）。以下为可验证目标（性能记录用临时基准，不写脆弱绝对耗时单测；实际值以 Phase 2 同机同轮旧/新复测原始数字为准）：

**核心 730 行窗口（Phase 1 release 中位数，5 轮；目标为相对同轮基线中位数；编译主导场景另设 ≥10× 设计目标）**

| 场景 | Phase 1 中位数 (ms) | 每行 (µs) | ≥5× 目标上限 (ms) | ≥10× 设计目标上限 (ms) | 说明 |
|:-----|-----:|-----:|-----:|-----:|:-----|
| HIGHLIGHT 字面量 | 24.825 | 34.01 | 4.97 | 2.48 | 编译约 96%，编译主导 |
| HIGHLIGHT regex `ERROR\|FATAL` | 45.632 | 62.51 | 9.13 | 4.56 | 编译主导 |
| HIGHLIGHT wholeWord（非 regex） | 25.060 | 34.33 | 5.01 | 2.51 | 编译主导 |
| HIGHLIGHT regex+wholeWord | 724.305 | 992.20 | 144.86 | 72.43 | 整词包装编译极重，≥5× 必达 |
| ROWTINT | 23.874 | 32.70 | 4.77 | 2.39 | 编译主导 |
| LEVEL 默认 6 级 | 135.497 | 185.61 | 27.10 | 13.55 | 编译 >99% |
| LEVEL 配置 3 级 | 66.697 | 91.37 | 13.34 | 6.67 | 编译主导 |
| JSON_STRUCTURED 显式（JSONL） | 125.570 | 172.01 | 25.11 | 12.56 | token 正则编译约 81% |
| `json_lines=true` 自动结构化（无图层，JSONL） | 125.139 | 171.42 | 25.03 | 12.51 | 同上，自动分支走计划 |
| JSON_FIELD_HIGHLIGHT regex（JSONL） | 26.203 | 35.89 | 5.24 | 2.62 | regex 编译约 98% |
| JSON_FIELD_HIGHLIGHT equals/contains/gt（JSONL） | 0.535/0.560/0.581 | 0.73/0.77/0.80 | 不回退 ≤10% | — | 非编译主导（from_str+比较）；不要求 5× |
| JSON_STRUCTURED + JSON_FIELD equals | 126.337 | 173.06 | 25.27 | 12.63 | 组合；不含解析复用 |
| 组合 5 层（HIGHLIGHT+LEVEL+ROWTINT+JSON_STRUCTURED+JSON_FIELD） | 184.176 | 252.30 | 36.84 | 18.42 | 组合 |
| TRANSFORM 字面量 | 54.051 | 74.04 | 10.81 | 5.41 | 编译主导 |
| TRANSFORM regex 捕获组 | 73.909 | 101.25 | 14.78 | 7.39 | 编译主导 |
| TRANSFORM regex+wholeWord | 827.687 | 1133.82 | 165.54 | 82.77 | 整词包装编译极重；≥5× 必达 |
| REPLACE 字面量 | 57.760 | 79.12 | 11.55 | 5.78 | 编译主导 |
| TRANSFORM+REPLACE 组合 | 143.649 | 196.78 | 28.73 | 14.36 | 编译主导 |

核心 100 行窗口同规则（Phase 1 已测部分中位数）：HIGHLIGHT 字面量 3.281ms→≤0.656ms、LEVEL 默认 18.624ms→≤3.725ms、JSON_STRUCTURED 17.594ms→≤3.519ms、JSONL 自动 17.057ms→≤3.411ms、JSON_FIELD regex 3.538ms→≤0.708ms、组合 25.225ms→≤5.045ms；其余受影响场景按同口径 ≥5×。

**宿主完整 RPC `read_display_rows`（Phase 1 已测场景；100/730 行 5 轮中位数）**

| 场景 | Phase 1 100 行 (ms) | ≥5× 100 行上限 | Phase 1 730 行 (ms) | ≥5× 730 行上限 | ≥10× 730 行设计目标 |
|:-----|-----:|-----:|-----:|-----:|-----:|
| 无图层 | 0.63 | 不回退 ≤10% | 1.76 | 不回退 ≤10% | — |
| HIGHLIGHT 字面量 | 5.23 | 1.05 | 32.81 | 6.56 | 3.28 |
| LEVEL 默认 6 级 | 29.10 | 5.82 | 204.82 | 40.96 | 20.48 |
| TRANSFORM 字面量 | 9.04 | 1.81 | 58.96 | 11.79 | 5.90 |
| JSONL 自动 | 19.49 | 3.90 | 139.68 | 27.94 | 13.97 |
| JSONL+HIGHLIGHT | 25.34 | 5.07 | 181.12 | 36.22 | 18.11 |

Phase 1 未测的宿主场景（HIGHLIGHT regex/regex+wholeWord、ROWTINT、LEVEL 配置级数、JSON_STRUCTURED 显式、JSON_FIELD regex、TRANSFORM regex/regex+wholeWord、REPLACE、TRANSFORM+REPLACE、组合 5 层等）在 Phase 2 必须用**同机同轮未修改旧实现/基线二进制**与预编译后新实现分别测量 100/730 行中位数并记录原始值，按同一 ≥5× 规则验收；不得只与 Phase 1 已测子集对比。

**回归/计划构建开销/内存口径：**

- 无图层、空图层、全部禁用/空配置、无 `json_lines` 路径：核心 730 行（基线 0.026ms）与宿主 100/730 行（0.63/1.76ms）中位数回退不超过 10% 测量噪声；直接单行公共 API `render_line_content`/`transform_content`（空图层/空配置/禁用层）不回退，不编译任何正则是确定性要求（测试计数/代码路径断言），不产生额外每行分配。
- 计划构建发生在视图提交而非逐行：Phase 2 单独测量 `compile_render_plan`/`compile_transform_plan` 典型配置耗时（依据成本分解：HIGHLIGHT 字面量 ~33µs、LEVEL 默认 ~190µs、JSON_STRUCTURED ~140µs、JSON_FIELD regex ~35µs、TRANSFORM 字面量/regex ~75–100µs，regex+wholeWord 重包装 ~1.1ms），并在同机同轮测量 `CommitPlan`/`SetDecorations`/`open_file` ack 中位数对比旧实现。验收：典型配置（不含 regex+wholeWord 重包装）单次计划构建目标 ≤0.5ms（量级），`CommitPlan`/`SetDecorations`/`open_file` ack 中位数不得出现显著回退（绝对增量 ≤2ms 且相对增幅 ≤10%；若基线 <10ms 以绝对 ≤2ms 为准）；regex+wholeWord 等重配置如实记录单次编译 ~1ms 量级（相对旧实现每行 ~1ms×730 仍为巨大净收益），不得出现百毫秒级 ack 增加。
- 计划复用/内存有界：同一视图重复读取/多窗口复用同一不可变计划（`Arc::ptr_eq`/`#[cfg(test)]` 编译计数确定性验证，无耗时断言），不重复编译；每会话计划内存仅 O(layers)（每层 1–2 个 regex + 预计算 token + JSON 字段配置），不随行数/窗口增长；无全局/线程局部动态缓存或历史视图累积；旧计划随视图替换/会话关闭/导出快照释放。

## Goals / Non-Goals

**Goals：**

- 每个视图布局只编译一次渲染/变换计划，窗口内逐行复用；宿主所有热读取/导出路径使用预编译计划。
- 预编译输出与旧逐行实现逐字段完全一致（`RenderedRow.line`、segments 顺序/start/end/style_token、rowStyle background/color token；变换输出字节一致）。
- 所有图层/源状态变更路径及时刷新计划，无跨视图/跨文件/跨会话泄漏；公共 core API 兼容；协议/前端/DTO/依赖不变。
- 计划与执行纯局部/不可变、线程安全、内存有界；非法配置静默降级语义与旧实现一致。

**Non-Goals：**

- 不修改图层语义、匹配规则、样式 token 格式、JSON 解析器/序列化行为、截断协议或导出格式；不新增图层类型/配置字段/功能。
- **明确不做行内/跨行 JSON 解析结果复用**，不改变任何场景下每行 `serde_json::from_str` 的调用次数、输入文本（`content.trim()`）、对象判定与失败回退语义；本轮只消除 JSON 配置/token 正则的逐行重新编译（`from_str` 基线仅 ~0.62µs/行，非瓶颈；如未来要优化解析次数须另立变更并提供独立基准与逐字段对拍）。
- 不修改 `compute_plan`/搜索/过滤扫描路径（`layers.rs` 中 `compute_base_visible_bitmap_observed` 的变换编译已经按图层一次性完成，本轮只优化每行 `transform_content` 及渲染热路径）。
- 不引入全局/线程局部 regex 缓存库、不新增依赖、不改 worker/Rayon 并发、不做并行逐行渲染（单行成本极小，避免调度与顺序风险）。
- 不修改协议/生成类型/前端、不升版本号、不发布、不归档；不触碰工作区第 1–5 轮既有未提交改动与 `access.rs`/`rpc.rs`/其他 OpenSpec 变更。

## Decisions

### 1. 采用“每视图不可变预编译计划 + 既有 API 兼容包装”

- 核心新增两个职责单一的不可变计划（命名在实现时可微调，原则不变）：
  - `RenderPlan`（`render.rs`）：由 `compile_render_plan(layers: &[RenderLayer], json_lines: bool) -> RenderPlan` 构建，保存按原顺序排列的已编译图层操作序列（每个操作持有已编译 `Regex`/整词包装 `Regex`、预计算 style token、JSON 字段配置等），以及 `json_lines` 自动结构化操作；提供 `render_line_with_plan(line, content, &plan) -> RenderedRow`（或等价方法）逐行执行，不重新编译/解析配置。也可暴露 `render_lines_with_plan` 供批量窗口使用。
  - `TransformPlan`（`layers.rs`）：由 `compile_transform_plan(layers: &[LayerSpec]) -> TransformPlan` 构建，按 `layers` 顺序一次性调用现有 `CompiledTransform::compile` 并保留可应用项（含 `demo.basics:anonymize`）；提供 `apply(&self, content: &str) -> String` / `transform_with_plan(content, &plan)`；`transform_content(content, layers)` 保持原签名，内部编译一次计划再应用（单行语义不变）。
- 兼容包装：
  - `render_line_content(line, content, layers, json_lines)` 签名与返回类型完全不变；内部编译一次计划并立即执行（直接调用语义/输出不变；不破坏现有调用方与测试）。
  - `render_visible_rows(source, plan, start_visual, count, transform_layers, layers, json_lines)` 签名不变；在窗口函数入口编译一次 `TransformPlan` + `RenderPlan`，循环内逐行应用计划，不再每行编译。
  - 宿主 `format_view_line(raw, layers, max_bytes, mark_truncated)` 保留；新增 `format_view_line_with_plan(raw, &TransformPlan, max_bytes, mark_truncated)`（或等价），`view_line_text` 同样有带计划版本；`Session` 热路径与 `ExportSnapshot` 使用计划版本。
- 理由：编译成本与视图（图层配置）绑定，而非与行绑定；计划不可变、无锁、无全局状态，所有调用路径显式传递/持有计划，天然线程安全且缓存失效点明确。

### 2. 计划构建与逐行执行语义逐项映射旧实现

- **渲染图层过滤/顺序**：`parse_render_layers` 已做文件夹级联禁用与系统托管过滤；编译计划与旧 `render_line_content` 一样按给定 `&[RenderLayer]` 顺序遍历，并跳过 `!layer.enabled || layer.is_system_managed`；不重排、不去重、不按 kind 分组。`groupId`/`enabled`/`isSystemManaged` 由解析后的 `RenderLayer` 决定；图层配置任何字段变化都会产生新的计划输入（见第 4 节刷新点）。
- **HIGHLIGHT**：编译时按旧 `text_matcher` 完全相同的优先级（`query` 非空否则 `pattern`）、空源返回 no-op、`regex`/`caseSensitive`/`wholeWord` 归一化、`RegexBuilder::new(if regex {source} else {escape(source)}).case_insensitive(!case_sensitive).build()`；`regex && wholeWord` 时调用 `compile_whole_word_wrapper(&base, !case_sensitive)` 得到 `Option<Regex>` 包装器（若返回 `None`，保留旧回退：`whole_word=true` 用普通 `find_iter` + `word_boundary_ok`，而不是整体丢弃层）；编译失败（`build().ok()?`）对应旧 `text_matcher` 返回 `None` -> 整个 HIGHLIGHT 无输出，计划保留为 no-op 或跳过（无副作用）。预计算 `highlight_style_token(color.trim(), opacity, is_search)` 与旧 `config_u32` 钳制规则（仅处理 Number、有限值 round/clamp 0..100，其他回退 100）完全一致。逐行：整词包装走 `whole_wrapper_spans` 同逻辑；否则 `find_iter` +（必要时）`word_boundary_ok` 过滤 `end > start`，按旧顺序输出段；颜色 token 每次 clone 字符串（输出相同）。不合并/不排序/不去重重叠嵌套区间。
- **ROWTINT**：编译时 `text_matcher` 与 `rowtint_style_token(color.trim(), config.get("opacity"))`（`normalize_tint_opacity` 规则：None/Null/空字符串/非法/非有限 -> 20；数字字符串/数字 round 后 clamp 0..100）一次算好。运行时仅匹配（有 whole_wrapper 用 `wrapper.is_match`，否则 `find_iter().any(word_boundary_ok)`），命中输出 `background_token=Some(token), color_token=None`，未命中 `(Vec::new(), None)`；空 query/非法 regex -> no-op。
- **LEVEL**：编译时按旧 `render_level` 自身规则（注意不要误用 `layers.rs::levels_from`/`DEFAULT_LEVELS` 的过滤层顺序）：`config.levels` 为数组时仅取非空字符串（按原顺序，保留重复），非数组/缺失时默认 `["ERROR","WARN","INFO","DEBUG","TRACE","FATAL"]`；每级颜色：内置 6 级用 `level_default_color`，其他用户级别用 `config.color` 或 `#3b82f6`；每级 `RegexBuilder::new(escape(level)).case_insensitive(true).build()` 编译一次，编译失败跳过该级（保留后续级别）；预计算 `highlight_style_token(color,100,false)`；运行逐级 `find_iter` + `word_boundary_ok` 输出段，保持级别顺序与段顺序。
- **JSON_STRUCTURED**：编译时预编译固定 token 正则 `"\"(?:\\\\.|[^\"\\\\])*\"|-?\\d+(?:\\.\\d+)?(?:[eE][+-]?\\d+)?|\\btrue\\b|\\bfalse\\b|\\bnull\\b"`（编译失败在旧实现返回空，静态模式实际不会失败，但保留防御分支），预计算 key/value token（`keyColor` 默认 `#3b82f6`，`valueColor` 默认 `#10b981`，均 100/非 search）。运行时：`trimmed = content.trim()`；非 `{` 开头直接返回空；`serde_json::from_str::<Value>(trimmed)` 且必须 `Value::Object`（否则返回空）；再 `find_iter` 生成段，字符串 token 用旧逻辑向后跳过 ASCII 空白判断下一字节是否为 `:` 决定 key token（保持 `cursor < bytes.len()` 边界；不改用 `Value` 结构决定 key，因为旧实现按文本扫描，数字/转义/嵌套键的 token 输出需逐字节一致）。
- **JSON_FIELD_HIGHLIGHT**：编译时按旧逻辑校验并预计算：`field = config.field.trim()` 非空；`operator = 非空字符串或 "equals"` 且须为 equals/contains/regex/exists/gt/lt；`value` 归一化：String 原样、Null/None 空串、其他 `Value::to_string()`；`operator != exists && value.is_empty()` -> no-op；`ignore_case = config_bool("ignoreCase")`；`operator == regex` 时预编译 `Regex::new(&value)`，失败 -> no-op（旧实现也直接返回空，非按行）；gt/lt 时 `parse_finite_f64(&value)`，失败 -> no-op；预计算 `color = config.color.trim()` 非空否则 `#ef4444` 与 `rowtint_style_token(color, config.get("opacity"))`。运行时仍必须对每行 `trimmed.starts_with('{')` + `serde_json::from_str` + `is_object` + `resolve_field_ref(&parsed, &field)`，比较逻辑完全保留：`equals_json_value`（String 大小写/精确、Bool 对 true/false 忽略 ASCII 大小写、Null、Number as_f64 与 parse_finite_f64 相等）、contains（仅字符串，ignore_case 时双方 to_lowercase）、regex（仅字符串 `is_match`）、gt/lt（仅 Number as_f64 严格比较）、exists（`found.is_some()`）；缺失字段/类型不符/非法 JSON/非对象返回空无样式。
- **json_lines 自动结构化**：若 `json_lines=true`，在显式渲染操作之后追加一个与显式 JSON_STRUCTURED 同配置（空 `Map` -> 默认颜色）的操作；即使显式也有 JSON_STRUCTURED 仍再输出一遍（保持旧实现重复 segments 的语义与顺序）。该自动分支必须由 `RenderPlan` 编译进操作序列（无显式图层时也编译/执行此操作，不能只在有图层时生效），且不因无图层而跳过。
- **本轮禁止改变 JSON 解析次数/回退语义**：`RenderPlan` 只缓存 JSON 配置解析结果（颜色 token、token 正则、JSON_FIELD field/operator/value/regex/number/ignoreCase）与 `json_lines` 自动操作，不缓存也不共享逐行 `serde_json::from_str` 结果；每个 JSON_STRUCTURED/JSON_FIELD_HIGHLIGHT/自动结构化操作仍按旧实现各自对 `content.trim()` 解析并各自判断非 `{`/非法 JSON/非对象失败回退。显式 JSON_STRUCTURED + JSON_FIELD + `json_lines=true` 并存时每行解析次数与段输出顺序/重复数量与旧实现相同。
- **段与行样式合并**：按计划操作顺序 `segments.extend(op_segments)`；`merge_row_style` 规则逐字保留（后层非 `None` 的 `background_token`/`color_token` 分别覆盖前层；一个通道为 None 时保留已有值；`None` 不覆盖）。不预合并跨层段，不改变 `RenderedRow.line`。
- **TRANSFORM/REPLACE/匿名化**：`TransformPlan` 按 `LayerSpec` 原顺序对每个层调用现有 `CompiledTransform::compile` 并保存 `Some` 项（`compile` 内部已实现：未启用/kind 非 TRANSFORM/REPLACE/`demo.basics:anonymize` -> None；空 `find` -> None；regex 模式非法正则 -> None；字面量 `regex::escape`；`caseSensitive` 默认 false -> 忽略大小写；`wholeWord` 在 regex 模式编译 wrapper，并在非 wrapper 路径按 `word_boundary_ok` 判断；`normalize_replacement` 校验捕获组是否存在（数字/命名）、`$$` 转义等，失败整体 no-op；`replace` 缺省空串；`demo.basics:anonymize` 使用 IPv4 正则与 `[MASKED]`）。计划逐行对当前字符串按顺序 `apply`（含整词 wrapper 的 `replace_whole_wrapper` / 字面量 case-insensitive replace_all / 非 regex wholeWord 的 boundary 回调），保持“每层输出是下一层输入”的链式语义与字节输出。`transform_content` 保持原签名并简化为“编译 `TransformPlan` 一次 + 逐层 apply”；不改变现有公开函数行为。
- **文本清洗/截断**：`clean_and_truncate_line` 位置/契约不变；`format_view_line` 仍先清洗截断（参数 `mark_truncated` 决定是否追加标记）再应用 TransformPlan，`read_display_rows` 用 10000+marker、`view_line_text` 预览用 200 不加 marker、导出用 10000+marker；不把变换前移到截断前或反过来。


### 3. 公共 API 兼容与调用方迁移（逐调用点清单）

已按当前工作区（含第 1–5 轮未提交改动）`grep` 核对全部 `render_line_content`/`render_visible_rows`/`transform_content`/`format_view_line`/`view_line_text`/`rendered_*` 调用点；生产热路径逐条迁移如下，**不得遗留任何逐行编译调用点**：

| 文件/位置 | 当前实现（现状） | 改造后（本轮） |
|:-----|:-----|:-----|
| `crates/loglayer-core/src/render.rs::render_line_content`（L545） | 每行遍历图层并调用 `apply_layer` -> 每层 `text_matcher`/`render_level`/`render_json_*` 逐行编译 | 保留原签名/返回类型（公共 API 与 core 测试/`tests/parity_harness.rs` 兼容）：内部 `RenderPlan::compile(layers, json_lines)` 一次并执行 `render_line_with_plan`；单行直接调用每次调用编译一次（无会话上下文，不在本轮改为全局缓存）；无图层且 `json_lines=false` 空计划短路返回空段/无样式 |
| `crates/loglayer-core/src/render.rs::render_visible_rows`（L607）及 `prepare_visible_line_text`（L597） | 循环内 `prepare_visible_line_text` 每行调用 `transform_content`（逐行编译），并每行调用 `render_line_content`（逐行编译） | 保留原签名；在 `count==0`/越界短路后、循环外编译 `TransformPlan::compile(transform_layers)` 与 `RenderPlan::compile(layers, json_lines)` 各一次；循环内用带计划清洗截断+`transform_plan.apply` + `render_line_with_plan`；可见行选取/物理行号/截断/失败跳过/输出不变 |
| `crates/loglayer-core/src/layers.rs::transform_content`（L1267） | 每行每层调用 `CompiledTransform::compile` | 保留原签名/返回类型；内部编译 `TransformPlan` 一次并逐层 apply；作为单行兼容入口（直接调用仍一次编译）；新增 `TransformPlan` 供宿主/窗口复用 |
| `crates/loglayer-local/src/state.rs::format_view_line`（L1659） | 共享 `format_view_line`/`view_line_text`（L1659-1678）：`clean_and_truncate_line` + `transform_content(&content, layers)` 每行重编译 | 保持 `pub(crate)` 边界与旧函数签名（旧包装内部编译一次 `TransformPlan`，仅兼容/测试）；新增 `pub(crate) format_view_line_with_plan(raw, &TransformPlan, max_bytes, mark_truncated)` 与 `view_line_text_with_plan(source, &TransformPlan, physical, max_bytes, mark_truncated)`；生产热路径全部改调带计划版本 |
| `crates/loglayer-local/src/display_view.rs::read_display_rows`（L137-204） | L183 `format_view_line(&raw, &self.layers, ...)` 逐行变换编译；L184 调 `rendered_display_parts` -> L113 `render_line_content(..., &self.render_layers, self.json_info.is_json_lines)` 逐行渲染编译；过滤视图按每个连续物理段重复 `read_physical_window`（小间隙隐藏行会拆成大量稀疏读取） | L183 改 `format_view_line_with_plan(&raw, &self.transform_plan, ...)`；`rendered_display_parts` 改调 `render_line_with_plan(physical, text, &self.render_plan)`（`json_lines` 已编译进计划，不再每行传 bool）；同时将相邻可见行间 ≤4 行隐藏间隙合并进同一物理窗口批量解码（隐藏行只解码不渲染，跨度上界 (1+4) 行/可见行、输出/占位行逐字段不变），避免过滤视图的固定开销吞掉渲染加速；`RenderSegment`/`RowStyleTokens` 映射不变 |
| `crates/loglayer-local/src/state.rs::read_visible_lines`（L658-706） | 无过滤分支 L675 `format_view_line(&raw, &self.layers, ...)`；过滤分支 L693 `view_line_text(&self.source, &self.layers, ...)`；两者 L681/L700 调 `rendered_line_json` | 无过滤用 `format_view_line_with_plan(..., &self.transform_plan)`；过滤用 `view_line_text_with_plan(..., &self.transform_plan, ...)`；`rendered_line_json`（L708-713）改 `render_line_with_plan(physical, &text, &self.render_plan)`；JSON 输出字段逐字段不变 |
| `crates/loglayer-local/src/state.rs::read_lines_by_indices`（L746-761） | L749 `view_line_text(&self.source, &self.layers, idx, PREVIEW_LINE_MAX_BYTES, false)`（仅文本预览，无 segments） | 改 `view_line_text_with_plan(&self.source, &self.transform_plan, idx, 200, false)`；仍只应用变换（含预览 200 字节、不追加 marker） |
| `crates/loglayer-local/src/state.rs::search_results_page`（L762-810） | L785 `view_line_text(&self.source, &self.layers, physical, RENDER_LINE_MAX_BYTES, true)` | 改 `view_line_text_with_plan(&self.source, &self.transform_plan, physical, 10000, true)`；输出 `rank/visualIndex/content/hidden` 不变 |
| `crates/loglayer-local/src/export_view.rs::ExportSnapshot`（L72-77）与 `Session::export_snapshot`（L81-98） | 快照当前字段：`source: Arc<SourceFile>`、`visible: Option<Arc<LineBitmap>>`、`layers: Vec<LayerSpec>`（克隆 `self.layers`）、`visible_len: u64`、`source_path: PathBuf`、`source_baseline: ExportSourceBaseline`；**每行调用 `format_view_line`/`view_line_text` 重新编译变换** | 在 `ExportSnapshot` 增加不可变快照字段 `transform_plan: Arc<TransformPlan>`（`export_snapshot` 时 `self.transform_plan.clone()` 或 `TransformPlan::compile(&layers)` 构建一次；与 `self.layers` 同一快照配置，保留 `layers` 字段兼容现有测试/接口）；`rows_window`（L137-178）无过滤分支 L151 改 `format_view_line_with_plan(&raw, &self.transform_plan, ...)`，过滤分支 L165 改 `view_line_text_with_plan(&self.source, &self.transform_plan, ...)`；快照独立对象，锁外导出不再访问会话计划，不受后续图层修改影响 |
| `crates/loglayer-local/src/host.rs` 读取 RPC（`read_display_rows` L2596、`read_visible_lines` L2537、`get_lines_by_indices` L2614、`get_search_results_page` L2718 等） | 均委托 `Session` 方法 | 无需直接改动调用逻辑；随 `Session` 方法迁移自动使用计划；确认无直接 `render_line_content`/`transform_content` 遗留（grep 核对） |
| `crates/loglayer-core/src/layers.rs` 测试（L1467/1519/1624/1640/1650/1708-1715）、`render.rs` 测试（L670-1017）、`crates/loglayer-core/tests/parity_harness.rs`（L319-349） | 测试/公共 API 直接调用 `render_line_content`/`transform_content`/`render_visible_rows` | 保留旧签名兼容并继续通过；新增对拍测试同时直接调用旧参考与计划 API，证明行为兼容 |

- **不改签名**：`render_line_content`、`render_visible_rows`、`transform_content`、`clean_and_truncate_line`、`parse_render_layers`、`parse_layers`、`lib.rs` 既有导出全部保留，返回结构/序列化字段不变。新增计划类型与带计划函数为**增量公开 API**（core 需供 `loglayer-local` 使用；不修改协议/生成类型，`npm run protocol:check` 无漂移）。
- **逐行调用点结论**：改造后唯一“单次调用内部编译一次计划”的入口是公共兼容函数 `render_line_content`/`transform_content`/旧 `format_view_line`/`view_line_text`（为 API/单测兼容保留，非宿主热路径）；宿主/窗口所有循环内逐行调用点全部使用预编译计划。收尾需 grep/代码审查确认 host 热路径无 `render_line_content`/`transform_content`/`format_view_line` 逐行调用。

### 4. 计划失效点、全部赋值路径与封装（编译期防遗漏）

- **不宜只靠调用者记得刷新**：`Session` 当前 `pub layers`、`pub layers_json`、`pub render_layers`、`pub json_info` 可被任意路径直接赋值；若计划只在新代码路径手动刷新，未来或测试直接赋值会导致旧计划被使用。选定方案：**把渲染输入与计划封装进 `Session` 的私有渲染状态（或私有字段）+ 受控方法**，外部模块只能通过方法改写，未走方法在 Rust 编译期失败：
  - 私有状态（示意）：`ViewRenderState { layers: Vec<LayerSpec>, layers_json: String, render_layers: Vec<RenderLayer>, json_lines: bool, render_plan: Arc<RenderPlan>, transform_plan: Arc<TransformPlan> }`，或 `Session` 中这些字段改私有（不再 `pub`），配套只读访问器 `layers()`/`layers_json()`/`render_layers()`/`json_info()` 等；协议快照/DTO 序列化仍从同一数据生成，字段/格式不变。
  - 受控更新方法（尽力保证原子性与最小重建）：
    1. `Session::install_layers(layers: Vec<LayerSpec>, layers_json: String)`：由调用方提供解析后的 DTO；内部按旧逻辑 `parse_render_layers_from_json(&layers_json)`（或接受已解析 `render_layers`）并重建 `transform_plan`（从 `layers`）与 `render_plan`（从 `render_layers` + 当前 `json_lines`）。供 `CommitPlan` 与 `SetDecorations` 共用；颜色/query/顺序/level/启停等任意配置修改必然重建。
    2. `Session::set_json_info(json_info: JsonLinesInfo)`：更新 `json_info`；比较 `is_json_lines` 布尔值，仅在变化时（或保守总是）重建 `render_plan`（自动 JSON 结构化计划）；`transform_plan` 可复用（图层未变）。供 `CommitEncoding`、`watch::try_commit_refresh` 共用。
    3. `Session::open_with_progress` 构造私有状态时直接以 `layers=[]`、`layers_json="[]"`、`render_layers=[]` 与已检测 `json_info` 调用统一构建函数（`RenderPlan::compile(&[], json_info.is_json_lines)`，确保打开即 JSONL 的自动结构化计划可用）。
    4. 测试/兼容 helper：`refresh_render_plans()`（幂等审计/测试用，按当前私有输入重建两计划）与测试将图层直接写入时改调 `install_layers`/`set_json_info`；因字段私有，未更新调用点会在实现阶段直接编译报错，不存在“忘记刷新”的静默遗漏。
- **当前代码全部赋值点（含测试辅助，已核对）**：
  1. 生产 `crates/loglayer-local/src/state.rs::Session::open_with_progress` L1786 `Session { ... }` 字面量：`json_info` 由 L1763 `detect_json_lines(source.json_sample_lines(200))` 生成，`layers_json: "[]"`、`layers: Vec::new()`、`render_layers: Vec::new()`（L1793-1795）→ 初始化私有状态时同时编译空图层 + `json_info.is_json_lines` 自动计划（打开 JSONL 文件时无显式图层仍自动结构化）。
  2. 生产 `crates/loglayer-local/src/host.rs` `HostMsg::CommitPlan` L653-655：`session.layers = layers; session.layers_json = layers_json; session.render_layers = parse_render_layers_from_json(&session.layers_json);`（随后 L657 `replace_result`）；计划缓存命中/未命中均汇聚到此提交分支 → 改调 `install_layers`（`replace_result` 不改变图层配置，不触发计划重建，避免不必要编译）。
  3. 生产 `crates/loglayer-local/src/host.rs` `RpcCommand::SetDecorations` L1350-1352：`session.layers = parsed_layers; session.layers_json = layers_json; session.render_layers = parse_render_layers_from_json(...)`（**不调用 `replace_result`**）→ 必须改调 `install_layers`；否则该路径会漏刷（本轮重点测试场景）。
  4. 生产 `crates/loglayer-local/src/host.rs` `HostMsg::CommitEncoding` L551：`session.source = Arc::new(new_source); session.json_info = json_info; session.replace_result(...)`；`layers/layers_json/render_layers` 保留不变；编码切换后 `json_info` 由 L1175 `detect_json_lines(new_source.json_sample_lines(200))` 生成，可能改变 `is_json_lines` → 改调 `set_json_info(json_info)` 以重建自动 JSON 计划。
  5. 生产 `crates/loglayer-local/src/watch.rs::try_commit_refresh` L138：`session.json_info = json_info; session.replace_result(plan)`；`WatchRefresh.json_info` 在 `watch.rs::refresh` 由新源样本重新 `detect_json_lines(new_source.json_sample_lines(200))`（约 L303）生成，覆盖 append/rewrite/truncate 全部刷新；`layers/layers_json/render_layers` 保留（`WatchSnapshot` 复制 `session.layers`，不修改 render layers）→ 改调 `set_json_info(json_info)`，`is_json_lines` 变化时重建渲染计划。
  6. 测试辅助 `crates/loglayer-local/src/export_view.rs` `open_with_plan` L197-211：`session.layers = layers; session.search_config = search; session.replace_result(...)`（未设 render_layers/json_info）→ 改为 `install_layers`/受控 layer setter（若只设置 `LayerSpec` 则通过方法更新 `layers` 并重建 `transform_plan`，`render_plan` 按当前 `render_layers/json_lines` 重建，保持测试原输出）。
  7. 测试辅助 `crates/loglayer-local/src/watch.rs` `open_session_with_plan` L327-336：同样 `session.layers = layers; ... replace_result(...)` → 改调同一受控方法/`refresh_render_plans()`。
  8. 其他位置：`watch::take_snapshot` L65 仅克隆读取 `session.layers`；`host.rs` L817/L1138/L1296 仅克隆读取 `layers`/`layers_json`；`state.rs` 快照 L520-523 仅读 `json_info`；无其他 `session.layers =`/`session.render_layers =`/`session.json_info =` 赋值（当前工作区 grep 全量核对）。实现时把字段改私有后编译器会强制所有读写点迁移并捕获任何遗漏。
- **缓存归属与并发/隔离**：计划属于 `Session` 视图状态（每个文件会话一份），不跨会话共享；`ExportSnapshot` 持有其自身计划 Arc/副本快照；核心 `RenderPlan`/`TransformPlan` 无全局状态、无内部可变性（`Regex` 线程安全、执行只读），可安全在会话锁内/导出线程使用。
- **失效语义**：不做基于配置哈希/序列化的缓存查询（会有规范化漂移、碰撞、每次读取计算 key 的开销；且 `Value` 配置对象保留顺序/类型细节，简单哈希不足以证明语义等价）；改为**结构上单一更新路径**（上述封装方法），计划只随解析后的图层数据和 `json_lines` 变化。`enabled`/顺序/`groupId`/`isSystemManaged`/`config` 任意变化（包括仅颜色变化）通过解析后的 `RenderLayer`/`LayerSpec` 反映到新计划；`layers_json` 不合法时 `parse_render_layers_from_json` 退化为空列表，计划为空（与旧渲染结果一致）。
- **并发**：`Session` 由 `Mutex` 保护；读取时持锁取计划引用/快照（`Arc::clone`）后按现有锁粒度使用；`ExportSnapshot` 克隆计划后锁外可用。不同会话/不同文件计划完全独立，旧会话替换/关闭时随 `Session` 释放；旧视图读取请求在锁内校验会话/版本栅栏后才读取；并发新提交重建计划替换 `Arc`，旧 Arc 引用方（如进行中导出）仍使用旧视图快照，新读取使用新 Arc，无数据竞争。
- **内存上限**：每计划仅保存图层级编译产物（每层 1–2 个 `Regex`、预计算短字符串 token、JSON 字段配置），大小 O(图层数 × 配置 regex 大小)，不含逐行数据；不做 JSON 解析缓存，无跨行 `Value` 保留；无全局 LRU/`OnceLock` 动态缓存，故不存在跨会话无界增长或过期条目；计划随视图替换/会话关闭释放。
- **非法配置静默降级**：编译失败/空配置/禁用层 -> 计划阶段丢弃为 no-op，不 panic、不报错、不影响其他层/后续层、不改变返回结构；与旧实现逐行返回空段的语义等价（但省去每行重复无效工作）。`parse_render_layers`/`parse_layers` 现有错误处理不变。

### 5. 为什么不做其它方案（含已否决的行内 JSON 解析共享）

| 方案 | 描述 | 收益/问题 | 结论 |
|:-----|:-----|:----------|:-----|
| A. 每视图预编译计划 + 既有 API 兼容包装（选定） | `RenderPlan`/`TransformPlan` 随 Session 状态重建；读取/导出/窗口 API 复用 | 消除每行编译（基线中占 80%–99.9%）；缓存归属/失效点明确；无全局状态；输出逐字段可对拍；公共签名不变 | **采用** |
| B. 在 `render.rs` 每个函数用 `static OnceLock`/全局 LRU 缓存 regex | 按配置/查询字符串缓存编译结果 | 全局状态/锁竞争；缓存键需完整配置规范化（颜色/大小写/wholeWord/levels/JSON 字段等）易漏字段导致语义错误；跨会话内存无界或需淘汰策略；与“每视图隔离”冲突；仍无法缓存 LEVEL 列表/JSON 字段等组合，收益有限且风险高 | 否决作为主方案 |
| C. 把编译结果放进 `LayerSpec`/`PlanResult` | 给图层结构增加 runtime regex 字段 | `LayerSpec` 参与 `Clone`/`Debug`/序列化/DTO/工作区持久化/缓存键与测试比较，混入不可序列化运行时字段会破坏协议/持久化/比较语义；`PlanResult` 是每文件每次 plan 计算产物且与 render layers 解析分离；职责混杂 | 否决 |
| D. 在每个 render 函数内部做局部 `OnceLock` 静态缓存固定正则（如 JSON token 正则） | 仅缓存 `JSON_STRUCTURED` 固定 token regex 等常量 | 固定正则可共享，但收益远小于消除所有逐行配置编译；需注意 `OnceLock` 初始化后不可释放/配置无关常量尚可，但 HIGHLIGHT/LEVEL/TRANSFORM/JSON_FIELD 动态配置仍每行编译；不解决主要成本。计划内一次性编译固定正则（每次视图一次，成本 ~140µs）已足够，不引入全局状态 | 不作为主方案；可在计划内编译，无需全局 |
| E. 按行并行渲染/多线程分摊成本 | 用 Rayon 并行渲染 730 行 | 每行编译成本可通过并行降低墙钟，但浪费 CPU、占用 worker、破坏输出顺序、单行仍慢；根因是每行重复编译而非 CPU 并行不足 | 否决（先根除重复编译） |
| F. 仅在 `Session` 手工缓存 `render_layers` 编译结果但不改 `layers.rs` 变换 | 只优化渲染层 | TRANSFORM/REPLACE 基线 54–828ms/730 行同样严重，且 `format_view_line` 在渲染前逐行变换；必须同时预编译变换计划 | 不完整，否决 |
| G. 变换正则改字节匹配/跳过语义 | 用原始字节/简化替换代替 regex | 需保持 Unicode 整词边界/捕获组/转义/大小写与 `regex` 语义逐字节一致，风险高；预编译后剩余变换成本 <1µs/行，收益上限低 | 否决 |
| H. 行内复用一次 JSON 解析结果（共享 `serde_json::from_str`） | 同一行多个 JSON 层共享一次解析 `Value` | `from_str` 单条约 0.62µs，相对每行 140µs token 正则编译 <1%；预编译后已非瓶颈；共享解析会改变 JSON_STRUCTURED/JSON_FIELD 各自解析次数与错误回退边界，需额外证明重复输出/顺序/非对象/非法 JSON 完全一致，复杂度与语义风险大于收益 | **明确不做（Non-Goal）**：本轮只预编译配置/正则，不改变 JSON 解析次数/回退语义 |
| I. 线程局部缓存计划/编译 regex | thread_local 避免锁 | 请求线程不固定、每个线程重复缓存导致内存乘法增长与失效/陈旧风险；无法随 Session 图层变化及时失效；全局分配/清理复杂 | 否决 |

### 6. 测试策略（ATDD 先红后绿）

- **不依赖脆弱绝对耗时单测**：正确性用逐字段对拍/黄金夹具；计划复用用确定性计数/计划身份断言；性能用临时基准（Phase 2 复测）记录实际值，不写入 CI 硬耗时断言。
- **旧逐行参考实现**：在 `render.rs`/`layers.rs` 的 `#[cfg(test)]` 模块保留一份“旧实现参考路径”（或黄金快照夹具）：按当前 `render.rs::apply_layer` 旧逻辑逐行重新编译配置 + 旧 `transform_content` 逐层编译的独立函数（测试专用，不参与生产编译），对每个输入比较 `RenderPlan`/`render_line_with_plan` 与参考输出的 `RenderedRow` 全字段（`line`、segments 长度/顺序/start/end/style_token、row_style background/color token），以及 `TransformPlan` 与参考变换的完整输出字符串；并用显式黄金断言固定典型 token/区间（防止两边同时写错）。
- **覆盖矩阵（逐项对照旧代码实现，不依赖抽象假设）：**
  - **LEVEL**：默认 6 级列表与顺序（`render_level` 的 `["ERROR","WARN","INFO","DEBUG","TRACE","FATAL"]`，**不得误用过滤层 `levels_from`/`DEFAULT_LEVELS` 的 `INFO/WARN/ERROR/...` 顺序**）；配置 `levels` 含重复项、空字符串、非字符串混合、非数组/缺失回退默认、未知级别使用 `config.color` fallback、内置级别忽略 `config.color` 用默认色；大小写不敏感字面量转义（含元字符级别）；`word_boundary_ok` 与多字节中文/全角标点边界；多级别段顺序与重复输出。
  - **HIGHLIGHT/ROWTINT**：`query` 与 `pattern` 优先级（`query` 非空优先、空 query 回退 pattern、两者空 no-op）；regex 模式原样 vs 非 regex `regex::escape`；`caseSensitive` 开/关；`wholeWord` 非 regex 用 `word_boundary_ok`、regex 用 `compile_whole_word_wrapper`（含多分支 `foo|foobar`、重叠匹配、wrapper 返回 None 时回退普通 find_iter+word_boundary_ok）；非法 regex 静默 no-op；空 query；HIGHLIGHT `color`/`opacity`（数字/字符串/越界/NaN/非法回退 100）/`isSearch` token；ROWTINT `opacity`（缺省/null/字符串/越界/非法回退 20）与颜色 trim；多层段顺序、每层 token clone、`rowStyle` 两通道按层覆盖与 None 不覆盖。
  - **JSON_STRUCTURED / JSON_FIELD_HIGHLIGHT**：`JSON_STRUCTURED` 显式、`json_lines=true` 自动、两者并存重复段、非法 JSON/非 `{` 开头/数组/标量/空值/嵌套对象/转义字符串/数字科学计数/true/false/null、key 与 value token 颜色（含默认与自定义）；`JSON_FIELD_HIGHLIGHT` 配置归一化（field trim/空、operator 缺省或未知、value String/Null/None/其他 `to_string`、空 value 非 exists no-op、ignoreCase、regex 非法 no-op、gt/lt 非法数值 no-op）、字段路径（嵌套点路径、数组下标、字面点号键的 `resolve_field_ref` 语义）、6 种比较语义（字符串布尔 null 数值类型不符/缺失）、非 JSON/解析失败/非对象回退；每行不得改变解析次数/回退（不做共享解析）。
  - **TRANSFORM/REPLACE/demo**：`find`/`replace` 空值、`regex`/`caseSensitive`/`wholeWord`、数字捕获组 `$1`/`${1}`、命名组 `${name}`、`$$` 转义、不存在组号整体 no-op、非法 regex no-op、未启用/未知 kind no-op、`demo.basics:anonymize`、多层链式顺序与输出字节；`format_view_line` 清洗/截断/marker 顺序与变换应用；无变化结果逐字节一致。
  - **组合渲染输入**：上述层任意组合与顺序（HIGHLIGHT+ROWTINT+LEVEL+JSON_STRUCTURED+JSON_FIELD+json_lines 自动）的段顺序与 rowStyle 覆盖顺序、仅 color_token 的假设路径、重叠/嵌套高亮不合并；禁用层/`enabled=false`/`isSystemManaged=true`/`groupId` 文件夹级联禁用/未知 kind 层；无图层/空计划/全部禁用层直接返回空 segments 且 `row_style=None`、无正则编译；多编码（UTF-8/GBK/UTF-16 LE/BE）、CRLF（渲染前移除 CR，`\r` 不匹配）、行内 LF 转空格、UTF-8 BOM、超长行 10000 字节 UTF-8 字符边界截断与 marker 开关、200 字节预览无 marker、空行/空内容、中文整词边界/全角标点；`render_visible_rows`/直接 `render_line_content` 输出与旧参考逐字节一致。
- **宿主/会话刷新与隔离测试**（`loglayer-local`）：
  - 构造 Session 后分别经 `open`（含 JSONL 文件打开后无显式图层自动结构化）、`CommitPlan`（替换/禁用/重排/配置修改/仅颜色变化 token 更新/改 query/改 `json_lines`）、`SetDecorations`（含仅颜色变化后下一窗口 segments token 立即更新，不依赖 `replace_result`）、`CommitEncoding`（切换编码改变行内容且 `json_info.is_json_lines` 变化时重建自动结构化计划）、watch append/rewrite/truncate 提交（`try_commit_refresh` 更新 `json_info`/源后读取新内容与自动 JSON 计划）后调用 `read_display_rows`/`read_visible_lines`/`read_lines_by_indices`/`search_results_page`/`rows_window`，断言输出与用新图层/新 `json_lines` 即时编译的参考逐字段一致，且不残留旧视图的 segments/rowStyle/token；`Session` 计划在未变更图层/源码状态时多次读取复用同一 Arc（`Arc::ptr_eq`）并在变更后更换（确定性，不用耗时）。
  - 两个独立 Session 不同图层并发/交替读取结果互不串扰；旧会话被替换/关闭后其计划不作用于新会话；`ExportSnapshot` 在会话图层随后变化后仍输出快照时图层的结果（与旧快照克隆语义一致），并断言快照表结构/构造代码确实持有自己的计划（而非每行从 `layers` 重编译）。
  - 行读出经固定编码/CRLF/BOM/超长行/JSONL 与核心参考输出逐字段一致；现有 `display_view`/`export_view`/`host` 相关测试保持通过，`npm run protocol:check` 无漂移。
- **失效点/赋值路径检查**：因 `Session` 渲染输入字段私有化 + 受控 setter，实现后以 `cargo check` 确认无绕过路径；单测覆盖上述 7 个已知赋值点及测试辅助迁移；新增赋值点若直接访问字段将无法编译。
- **实现前红灯**：先新增计划 API/测试（对拍、刷新/隔离、复用断言）在旧实现上失败或无法编译（计划 API 尚未存在）；再实现计划与迁移路径使其转绿；最后按“代码简化”技能检查计划类型/函数职责与重复代码（避免过度抽象），保持不引入无关功能。

### 7. 对抗式复核（先假设方案是错的）

| 攻击点 | 质疑 | 应对/证据 |
|:-------|:-----|:----------|
| 计划与旧逐行实现存在细微语义漂移 | 颜色默认值/opacity 非数字/LEVEL 默认列表 vs 过滤层默认列表/wholeWord wrapper 编译失败回退/JSON token 判定/非法配置提前 no-op 与逐行 no-op 不等价？ | 逐项对照旧代码行号编写编译/执行映射；保留 `#[cfg(test)]` 旧参考实现做矩阵对拍；黄金夹具固定 tokens/segments；对每个提前 no-op（空 query、非法 regex、非法 JSON_FIELD 配置、编译失败）证明旧函数对所有输入恒返回空/无副作用；注意 `text_matcher` 的 `compile_whole_word_wrapper` 返回 None 时旧逻辑仍按 `whole_word` 普通边界的回退，计划必须保留 `whole_word` 与 `Option<wrapper>` 两字段而不是直接 no-op。 |
| `json_lines`/编码/监视变更后仍用旧计划 | `Session::read_display_rows` 持有计划字段但某条提交路径（`SetDecorations` 不调用 `replace_result`、`CommitWatch` 只更新 `json_info`、`CommitEncoding` 更新源/json_info）忘记重建；或测试直接赋值 `session.layers` 绕过 | 不只靠调用者：把渲染输入字段私有化/收敛进 `ViewRenderState`，只能经 `install_layers(layers, layers_json)`/`set_json_info(json_info)`/构造方法改写并原子重建计划，直接赋值在编译期报错；已核对全部 5 个生产点（`open_with_progress`、`CommitPlan`、`SetDecorations`、`CommitEncoding`、`try_commit_refresh`）与 2 个测试辅助（`export_view.rs`、`watch.rs`）；新增单测逐路径断言输出随新图层/仅颜色 token/新 `json_lines` 变化且计划更换，旧配置不泄漏；跨文件/并发会话测试证明无泄漏。 |
| 公共签名/协议/前端被破坏 | 直接改 `render_line_content` 参数或 `DisplayRow`/`RenderSegment` 字段导致前端/旧调用编译失败 | 既有函数签名、`lib.rs` 导出、DTO/`layers_json` 零修改；新增计划 API 为增量；`cargo check --workspace`、`cargo test --workspace`、`npm run protocol:check` 验证；不触碰 `frontend/`、`crates/loglayer-protocol/`。 |
| JSON 解析次数/回退语义被改变 | 若在计划执行中共享解析可能改变显式+自动重复 segments、每个 JSON 操作独立失败回退、对象/非对象/非法 JSON 行为，以及 `json_lines=true` 自动分支的段顺序 | 本轮明确**不做任何 JSON 解析结果共享/缓存**（见 Non-Goals 与 Decision 2 的明确禁止项）：每个 JSON_STRUCTURED、JSON_FIELD_HIGHLIGHT、自动结构化操作仍按旧实现各自对 `content.trim()` 调用 `serde_json::from_str` 并判断对象/失败回退；对拍覆盖显式+自动重复、多 JSON_FIELD、非法 JSON、非对象、嵌套/转义键；`json_lines=true` 自动操作编译进 `RenderPlan` 且位于显式操作之后（无显式图层也执行）。 |
| 性能收益不达标/某些场景回退 | 只改部分调用点导致某些热路径仍逐行编译；计划构建/分发、Arc 克隆、每行临时分配或 DTO 序列化在无图层/轻量场景变慢；或某场景仍编译正则 | 已列全调用点表并逐项迁移（grep 核对无遗留逐行调用）；无图层/空配置短路直接返回空（不迭代空操作/不分发）；`render_visible_rows`/Session 一次窗口一次计划；Phase 2 用同机同轮旧/新 730/100 行基准覆盖矩阵含宿主全部场景、无图层/单行路径及 `CommitPlan`/`SetDecorations`/`open_file` ack 计划构建开销；目标 ≥5×（编译主导 ≥10×），无图层/单行 ≤10% 噪声、典型配置 ack 增量 ≤2ms 且 ≤10%；若不达标则先补测定位剩余编译点（如 `format_view_line` 未替换或漏调用），不添加脆弱时间单测。 |
| 内存无界/泄露 | 每视图计划持有大量 regex；多会话/频繁切视图累积旧计划；全局缓存不可控 | 无全局缓存；计划随 Session 替换/关闭释放；每个视图一份 O(layers)；单行 JSON Value 局部释放；不新增跨行/跨窗口数据；导出快照在导出结束释放；基准/代码检查确认无按行增长结构。 |
| 线程安全/并发串扰 | 计划共享 `Regex`/缓存若有 `RefCell`/可变状态会竞争 | `RenderPlan`/`TransformPlan` 完全不可变（无 `OnceCell` 可变解析、无内部可变统计）；`Regex` 为 `Send+Sync` 且 `find_iter` 纯函数；计划由 `Session` 锁保护/导出快照持有独立 Arc；并发会话测试覆盖。 |
| 改变既有未提交工作区或无关文件 | 实现触及 `host.rs`/`state.rs`/`watch.rs`/`docs/BENCHMARKS.md` 已有第 1–5 轮修改，误覆盖/格式化 | 实现仅对 `host.rs`/`state.rs` 做最小局部计划刷新改动，不改既有优化逻辑；不动 `source.rs`/`compressed.rs`/`parallel.rs`/`stats.rs`/`text_validation.rs`/`encoding.rs`/`access.rs`/`rpc.rs`/`docs/BENCHMARKS.md`；不 `git commit`/不格式化全文件/不改其他 OpenSpec；交付前 `git diff` 核对。 |

## Risks / Trade-offs

- [语义漂移风险最高的部分] `render_level` 默认列表/顺序、`JSON_FIELD_HIGHLIGHT` 配置归一化与 `equals_json_value` 细节、JSON_STRUCTURED 按文本扫描 key 判定、`text_matcher` 整词 wrapper 编译失败回退、`normalize_replacement` 非法模板回退、`format_view_line` 截断与变换先后顺序 → 逐行映射旧代码，保留旧参考实现对拍 + 黄金断言，覆盖全部边界与组合。
- [计划刷新遗漏] `Session` 字段由多条提交路径更新（`CommitPlan`/`SetDecorations`/`CommitEncoding`/`try_commit_refresh`/打开）且有测试直接赋值 → 渲染输入字段私有化/收敛进 `ViewRenderState`，只能经受控 setter（`install_layers`/`set_json_info`/构造）原子重建计划；已列出全部 5 个生产赋值点与 2 个测试辅助；新增单测逐路径断言输出（含仅颜色变化 token 更新）和计划身份；`watch.rs`/`export_view.rs` 测试构造同步迁移。
- [JSON 解析语义被误改] 明确不做行内/跨行解析复用，每个 JSON 操作保持旧实现各自 `serde_json::from_str`/失败回退/重复输出/顺序；`from_str` 0.62µs/行非瓶颈，预编译配置/正则已达标；若未来要改需另立变更并提供独立基准/逐字段对拍。
- [小路径回退/计划构建开销] 无图层/空配置/禁用层/单行直接 API → 空计划短路/禁止编译正则；计划只在视图提交时构建（典型配置 ~33–190µs，regex+wholeWord ~1.1ms），Phase 2 测量 `CommitPlan`/`SetDecorations`/`open_file` ack 并验证典型配置增量 ≤2ms 且 ≤10%、不出现百 ms 级回退；基准验证不回退。
- [内存/并发] 每会话一份不可变计划，无全局缓存；Arc 快照用于导出；释放随会话/快照；线程安全只读。
- [工具/环境限制] 本机如无 rustfmt/后续需 `cargo fmt` 时按 AGENTS 要求保持格式一致；Phase 2 验证需 `cargo check/test --workspace`、`npm run protocol:check`；性能复测记录实际环境与原始数字，不伪造。

## Migration Plan

无协议/存储/前端迁移。Phase 2 先新增红测（旧参考对拍矩阵、Session 刷新/隔离/复用、公共 API 兼容/协议无漂移）并确认失败；实现 `RenderPlan`/`TransformPlan` 及既有包装、逐调用路径迁移与计划刷新；转绿后运行 `cargo check --workspace`、`cargo test --workspace`、`npm run protocol:check`，按同机同轮旧/新实现复测 100/730 行核心与宿主 `read_display_rows` 全场景矩阵（含 Phase 1 未测宿主场景的同轮旧基线）、无图层/单行/禁用/空配置回归及 `CommitPlan`/`SetDecorations`/`open_file` ack 计划构建开销，追加真实原始值到 `design.md` 或仅在 `docs/BENCHMARKS.md` 最小 append 新章节（不覆盖既有未提交内容）。回滚仅需还原本轮核心/宿主/测试改动（无持久化/协议变化）。不升版本号、不发布、不归档。

## Open Questions

- `RenderPlan`/`TransformPlan` 最终命名与公开导出范围；是否将二者组合为单一 `ViewRenderPlan`（Session 持有统一结构）或两个独立字段（更贴合职责单一；实现时按调用便利性与清晰度选择，不预留多余抽象）。
- 渲染操作内部存储形式（enum `CompiledRenderOp` vs 按 kind 的枚举变体/小结构）以编译期配置解析简单、无动态分发开销/无重复代码为准；避免为“未来图层类型”做无需求抽象。
