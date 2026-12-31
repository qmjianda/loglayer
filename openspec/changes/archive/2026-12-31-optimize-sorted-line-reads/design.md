## Context

`crates/loglayer-core/src/source.rs` 的稀疏行目录每 1MiB 字节记录一个 `Checkpoint { offset, line }`。`LineIndex::locate(data, line)` 先对检查点二分查找，再从最近检查点逐行 `find_break` 前进到目标行；`SourceFile::raw_line`/`read_physical` 每次调用都重新走一遍 `locate`。同一 1MiB 块内约 19,500 行，逐行读取间隔 10–15k 行的稀疏行时会重复扫描大量前缀。

当前读取路径：

- `crates/loglayer-local/src/display_view.rs::Session::read_display_rows`：第 6 轮新增 `MAX_HIDDEN_GAP = 4`，只把相邻可见行间隔 ≤5 的段合并为一次 `read_physical_window`；真正稀疏（如 ERROR 命中平均间隔 6 行，隐藏间隙 5 > 4）、展开隐藏段或跨段时仍逐段/逐行从检查点重扫，且合并窗口会解码隐藏间隙行（虽然不渲染）。
- `crates/loglayer-local/src/state.rs::read_visible_lines`：无过滤分支使用顺序 `read_physical_window`（已快）；过滤分支逐可见行调用 `view_line_text_with_plan` → `source.read_physical` → `locate`。
- `state.rs::read_lines_by_indices`：最多 100 条任意顺序索引，逐条 `view_line_text_with_plan` → `read_physical` → `locate`；即使连续索引也逐行 locate。
- `state.rs::search_results_page`：最多 200 条 rank，逐条 `view_line_text_with_plan` → `read_physical` → `locate`；匹配位图 select 出的物理行升序但间隔通常 5–10 行，同一块内反复重扫。
- `crates/loglayer-local/src/export_view.rs::ExportSnapshot::rows_window`：无过滤分支用 `read_physical_window`；过滤分支逐可见行 `view_line_text_with_plan` → `read_physical` → `locate`。
- `crates/loglayer-core/src/render.rs::render_visible_rows`：窗口内逐行 `source.read_physical`（即使无过滤连续行也逐行 locate，未使用顺序游标）。

现有语义约束（必须逐字节保持）：

- `SourceFile::decode_line(bytes)` 先经 `line_content_bytes`（`encoding::trim_line_cr` 去掉行尾 CR）再按 `self.encoding` 解码；`read_physical` 返回该字符串。BOM 由行目录 `bom_len` 跳过；空文件、仅 BOM 文件 `line_count == 0`；末尾无换行时最后一行仍是有效行；UTF-16 LE/BE 换行是 2 字节码元，`find_break` 按偶数对齐扫描；超长行（>1MiB、>10000 字节）由调用方截断逻辑处理。
- `RawLineIter::from_line(index, data, line)`：`index.locate` 返回 `None` 时（`line >= line_count`、空源、仅 BOM、越界）返回 `None`；否则从目标行起点开始。`Iterator::next` 用同一 `find_break(data, pos, line_break)` 找行尾，`pos = break + line_break.len()`，行号逐次 +1；UTF-16 双字节换行、CRLF、末尾无换行与 `line_slice`/`raw_line` 使用完全相同的行切分函数。
- 第 6 轮已落地：`Session` 持有预编译 `RenderPlan`/`TransformPlan`（`Arc`），`ExportSnapshot` 持有自身 `TransformPlan`；`format_view_line_with_plan`（先 `clean_and_truncate_line`：去 CR、行内 LF→空格、UTF-8 边界截断到 `RENDER_LINE_MAX_BYTES`/`PREVIEW_LINE_MAX_BYTES` 并按 `mark_truncated` 追加标记，再应用变换计划）、`render_line_with_plan`、`rendered_line_json` 字段/顺序/回退语义不变。
- 宿主 `search_results_page` 上限 `min(count, 200)`；`read_lines_by_indices` 取前 100 条且跳过越界项；`read_display_rows` 折叠占位行不读源文本、真实行保留 `visual_index`/`hidden`/`fold` 字段；`read_visible_lines` 缺行输出 `Value::Null`；`render_visible_rows` 缺行/越界直接跳过。
- 约束：只做性能优化；不改协议/DTO/前端/依赖/版本；不提交、不归档；工作区已有第 1–6 轮未提交改动，实现时只对相关文件做最小局部 diff，不格式化/覆盖既有改动，不触碰 `access.rs`/`rpc.rs`/其它 OpenSpec。

### 基准环境与 Fixture（Phase 1 真实测量）

- 环境：WSL2 Linux（`6.6.87.2-microsoft-standard-WSL2`），Intel Core i5-13400（16 逻辑线程/8 核），内存 11GiB，`rustc 1.101.0`、`cargo 1.101.0`，release 构建。
- 真实日志 `/tmp/opencode/large_test.log`：1,311,409,579 字节，22,919,353 行，UTF-8，1251 个检查点（每 1MiB 一块；行数/块不固定，约 19,500 行，随行内容变化；例如行 1,000,000 所在检查点行号 984,649，块内偏移 15,351 行；行 6,000,003 所在检查点行号 5,999,769，块内偏移仅 234 行）。
- 核心基准：临时独立 Cargo 包 `/tmp/opencode/line_bench`（path 依赖 `loglayer-core`，`CARGO_TARGET_DIR=/mnt/d/Project/loglayer/target cargo build --release --offline`），直接打开真实 1.3GB 日志测量当前未修改代码；每场景预热 1 次后 7 轮（`render_visible_rows` 6 轮）取中位数并记录原始值。
- 宿主基准：当前工作区构建的 `target/release/loglayer --no-browser --port 12446 --allowed-root /tmp/opencode`，临时 Node 全局 WebSocket 脚本 `/tmp/opencode/host_bench2.mjs` 驱动 `open_file`/`apply_view`/`read_display_rows`/`read_visible_lines`/`get_lines_by_indices`/`export_visible_content`/`get_search_results_page`；每个场景预热 1 次后 5 轮（导出/730 行 3 轮）取中位数并记录原始值；RPC 耗时含 WebSocket 往返与 JSON 序列化。
- 导出同块 fixture `/tmp/opencode/export_fixture.log`：1.1MB/17,000 行，在第 16,000 + 6i（i=0..149）行写入 150 条 `[ERROR]`，过滤后全部命中位于同一 1MiB 块深处；`export_visible_content(format=txt)` 7 轮取中位数。
- Phase 1 临时基准程序、脚本、fixture、服务日志均位于 `/tmp/opencode` 且已在 Phase 1 结束时清理（保留既有 `/tmp/opencode/large_test.log`）；未实现任何生产/测试代码，未修改既有工作区改动。

### Phase 1 原始基线

**A. 核心 `raw_line`/`read_physical` 逐行 vs `RawLineIter::from_line` 游标（真实 1.3GB，release）**

| 场景 | 逐行（中位数 ms / 每行 µs） | 单次升序游标（中位数 ms） | 倍率（逐行/游标） |
|:-----|-----:|-----:|-----:|
| 同块间隔 6 行 ×150 @1,000,000（块内偏移 15,351 行）`raw_line` | 15.3677ms / 102.45µs | 0.1125ms | 136.57× |
| 同上（另一轮复测）`raw_line` | 14.0006ms / 93.34µs | 0.0984ms | 142.23× |
| 同块间隔 6 行 ×150 @5,000,000（块内偏移 17,967 行）`raw_line` | 10.2501ms / 68.33µs | 0.1200ms | 85.43× |
| 同块稀疏间隔 200 行 ×50 @1,000,000 | 2.6175ms / 52.35µs | 0.1659ms | 15.78× |
| 跨检查点间隔 6 行 ×150（检查点前 60 行起） | 1.5760ms / 10.51µs | 0.1312ms | 12.01× |
| 跨约 53 块间隔 7000 行 ×150 @5,000,000（跨度 1,043,000 行；此前误标为 5 块） | 8.9323ms / 59.55µs | 7.3265ms | 1.22× |
| 大间隙 2 行（1,000,000 与 11,000,000） | 0.1198ms | 70.3552ms | 0.00×（游标慢 587×） |
| 连续 730 行 @1,000,000 | 70.2995ms / 96.30µs | 0.1231ms | 571.12× |
| 同块间隔 6 行 ×150 `read_physical` 解码 vs 游标游走+解码目标 | 14.9799ms | 0.1075ms | 139.38× |
| 同场景逐行 `read_physical_window(row, 1)`（等价逐行 locate） | 14.9671ms | — | 1.00×（无收益） |

补充基线（同环境/同 fixture，7 轮中位数，临时程序 `/tmp/opencode/line_bench2` 已清理）：

| 场景（`raw_line` 逐行） | 中位数 (ms) | 原始值 (ms) |
|:-----|-----:|:-----|
| 单行 @1,000,000 | 0.0881 | [0.093, 0.088, 0.088, 0.088, 0.088, 0.088, 0.088] |
| 单行 @3,000,003 | 0.0922 | [0.101, 0.091, 0.092, 0.092, 0.092, 0.092, 0.092] |
| 重复 100 次同一行 @1,000,000 | 9.0433 | [9.043, 9.044, 8.864, 8.944, 9.003, 9.183, 9.126] |
| 乱序间隔 6 ×150 @1,000,000 | 13.9439 | [14.478, 14.14, 13.944, 13.824, 14.027, 13.874, 13.782] |
| 降序间隔 6 ×150 @1,000,000 | 13.8363 | [13.836, 13.755, 13.718, 13.845, 14.19, 13.863, 13.753] |

关键发现：同一 1MiB 块内逐行 locate 约 50–100µs/行；单行基线 0.088–0.092ms；重复/乱序/降序的逐行成本仍按每次访问重复 locate（重复 100 次 9.04ms，乱序/降序 150 行 13.8–13.9ms）；跨检查点/大间隙必须跳转检查点，否则纯游标会线性扫过整个间隙（大间隙慢 587×）；跨块宽间隔纯游标仅 1.22× 收益，但按块跳转后可只扫每块内目标区间。

**B. 宿主 RPC 现有成本（1.3GB，`target/release/loglayer`）**

| 场景 | 中位数 (ms) | 原始值 (ms) |
|:-----|-----:|:-----|
| `open_file` | 299.619 | 单次（含全量校验/索引） |
| `read_display_rows` 无过滤 100 @1,000,000 | 0.619 | [0.667, 0.619, 0.616, 0.615, 0.648] |
| `read_visible_lines` 无过滤 100 @1,000,000 | 0.662 | [0.662, 0.628, 0.874, 0.675, 0.590] |
| `get_lines_by_indices` 连续 100 @1,000,000 | 10.574 | [10.891, 10.574, 10.817, 10.542, 10.404] |
| `get_lines_by_indices` 间隔 6 ×100 @1,000,000 | 10.600 | [10.948, 10.600, 10.690, 10.123, 9.831] |
| `get_lines_by_indices` 间隔 6 ×100 @3,000,000 | 10.063 | [10.923, 10.020, 10.063, 10.103, 10.021] |
| `get_lines_by_indices` 乱序同集合 100 | 9.962 | [9.936, 9.823, 10.051, 9.979, 9.962] |
| `get_lines_by_indices` 宽间隔 400k ×50 | 2.806 | [2.832, 2.806, 2.761, 2.733, 3.002] |
| `apply_view` FILTER ERROR（一次计划扫描，可见 3,819,892 行） | 886.295 | 单次（不在本轮优化范围） |
| `read_display_rows` 过滤 ERROR 100 @visible 500,000（物理行约 3M，块内偏移 16,432） | 11.251 | [11.423, 11.616, 11.251, 11.045, 11.240] |
| `read_display_rows` 过滤 ERROR 730 @visible 500,000 | 45.362 | [45.362, 45.889, 43.539] |
| `read_display_rows` 过滤 ERROR 100 @visible 1,000,000（物理行 6,000,003，恰近检查点，块内偏移 234） | 1.133 | [1.187, 1.217, 1.133, 1.054, 1.052] |
| `read_visible_lines` 过滤 ERROR 100 @visible 500,000 | 11.383 | [11.350, 11.468, 11.383, 11.096, 11.811] |
| `export_visible_content` 过滤 rare（42 行跨整个 1.3GB 不同检查点块） | 5.913 | [6.033, 5.913, 5.709] |
| `export_visible_content` 过滤同块 fixture（150 行位于同一块深处） | 15.870 | [15.649, 15.687, 15.747, 15.870, 16.024, 16.266, 16.611] |
| `apply_view` SEARCH ERROR highlight（一次扫描，命中约 3.82M） | 750.641 | 单次（不在本轮优化范围） |
| `get_search_results_page` ERROR count=100 @rank 500,000（物理 3,000,003，块内偏移 16,432） | 11.583 | [12.022, 11.583, 11.148, 11.263, 13.069] |
| `get_search_results_page` ERROR count=200 @rank 500,000 | 23.082 | [24.306, 23.082, 23.886, 22.767, 22.780] |
| `get_search_results_page` ERROR count=730 @rank 500,000（内部上限 200，返回 200 行） | 22.746 | [22.746, 22.823, 22.521] |
| `get_search_results_page` ERROR count=100 @rank 1,000,000（物理 6,000,003，近检查点） | 0.933 | [1.005, 0.872, 1.004, 0.933, 0.839] |
| `get_search_results_page` ERROR count=200 @rank 1,000,000 | 1.894 | [2.003, 1.889, 1.783, 1.894, 2.317] |
| `get_search_results_page` ERROR count=200 @rank 2,000,000（物理 12,000,003，块内偏移 3,075） | 5.632 | [5.469, 5.718, 5.632, 5.612, 5.713] |

**C. 核心 `render_visible_rows`（真实 1.3GB，无图层，release）**

| 场景 | 中位数 (ms) | 原始值 (ms) |
|:-----|-----:|:-----|
| 无过滤 100 @1,000,000 | 9.895 | [9.951, 9.836, 9.895, 10.133, 8.998, 9.192] |
| 过滤 ERROR 100 @visible 500,000 | 9.767 | [9.767, 9.724, 9.657, 9.814, 9.629, 10.609] |
| 过滤 ERROR 730 @visible 500,000 | 37.358 | [38.999, 37.299, 37.676, 37.178, 37.046, 37.358] |

注：`compute_plan` FILTER ERROR 单次约 598.86ms，属于视图提交一次性成本，本轮不改。

## Goals / Non-Goals

**Goals:**

- 核心新增统一、无状态、`&self` 的物理行批量读取接口，返回输入顺序对应结果，语义与逐项调用 `read_physical` 完全一致。
- 所有受影响的稀疏/过滤/索引/搜索/导出/渲染热路径改用该接口，消除同一检查点块内重复 locate 与隐藏间隙无效解码；输出逐字段/逐字节不变。
- 同块间隔 6 行等典型稀疏读取相对基线 ≥10×（接近顺序游标上限）；宿主搜索页、过滤显示/可见行、预览、导出同块窗口、核心渲染窗口同步下降；连续无过滤/宽间隔/大间隙路径不回退。
- 无全局/跨请求缓存，内存有界，只读并发安全；不新增任何协议/前端/依赖/字段/版本变化。

**Non-Goals:**

- 不改 `LineIndex` 稀疏检查点格式、块大小、构建/追加算法；不引入新的字节偏移索引/全量行偏移数组（违反内存红线）。
- 不改 `compute_plan`/搜索/过滤/折叠/图层语义、预编译渲染/变换计划、缓存键或 RPC 协议。
- 不优化跨完全不同检查点块的稀疏访问（每行仍至少需从目标块检查点定位一次）；不保证跨块稀疏导出达到同块 10×（只要求不回退）。
- 不做 JSON 解析共享、不缓存解码结果、不做跨请求/跨行预取、不新增依赖。
- 不升版本、不发布、不归档、不提交；不触碰无关文件与既有未提交改动。

## Decisions

### 决策 1：核心统一批量接口 `SourceFile::read_physical_lines(&self, lines: &[u64]) -> Vec<Option<String>>`

- 契约：输出长度严格等于 `lines.len()`，`result[i]` 与 `self.read_physical(lines[i])` 完全相等（`Some(解码文本)`/`None`）；输入顺序即输出顺序。空输入返回空 `Vec` 且不触碰索引/数据；`line >= line_count`（含 `line_count == 0` 的空/仅 BOM 源、`line == line_count`）逐项返回 `None`；重复索引返回内容相同字符串（内部只解码一次后克隆）；乱序/降序输入按输入顺序回填，不改变调用方可见顺序。
- 解码语义：唯一目标行必须经 `self.decode_line(bytes)`（与 `read_physical` 同一函数，内部 `line_content_bytes`→`encoding::trim_line_cr`→`encoding::decode_bytes`），不复制去 CR/BOM/UTF-16/行内 LF 逻辑；行字节来自 `RawLineIter`（与 `line_slice` 共用 `find_break`）。
- 精确伪码（生产实现按此状态机，不引入全局/跨调用缓存）：

```text
pub fn read_physical_lines(&self, lines: &[u64]) -> Vec<Option<String>> {
    let n = lines.len();
    let mut out = vec![None; n];                 // n == 0 直接返回空 Vec
    if n == 0 || self.line_count() == 0 { return out; } // 空/仅 BOM：全部 None
    // 1) 只保留合法行号原始下标；越界（>= line_count）位置保持 None
    let mut order: Vec<usize> = (0..n)
        .filter(|&i| lines[i] < self.line_count())
        .collect();
    if order.is_empty() { return out; }
    // 严格升序快路径跳过排序；否则按 (line, 原始下标) 稳定排序
    if !order.windows(2).all(|w| lines[w[0]] < lines[w[1]]) {
        order.sort_by_key(|&i| (lines[i], i));
    }
    // 2) 按唯一行号升序读取；重复行只调用 cursor.read_line 一次后 clone 回填
    let mut cursor = SortedLineCursor::new(self);
    let mut pos = 0;
    while pos < order.len() {
        let line = lines[order[pos]];
        let first = pos;
        while pos < order.len() && lines[order[pos]] == line { pos += 1; }
        let text = cursor.read_line(line);       // None 也一致地回填
        for &i in &order[first..pos] {
            out[i] = text.clone();               // 重复项内容相同、保持原输入位置
        }
    }
    out
}
```

- 状态机与检查点判定（使用 `LineIndex` 现有公开字段，无需新公开 API）：

  `LineIndex` 已公开 `checkpoints: Vec<Checkpoint>`（`line: u64, offset: u64` 均公开）、`line_count`、`bom_len`、`line_break`、`size`。对 `line < line_count` 的合法行，其所属检查点下标为 `partition_point(|cp| cp.line <= line) - 1`（`line_count > 0` 时 `checkpoints[0].line == 0`，结果必存在；`line_count == 0` 或越界返回 `None`）。检查点块 `i` 的行区间为 `[checkpoints[i].line, block_end)`，其中 `block_end = checkpoints.get(i + 1).map(|c| c.line).unwrap_or(line_count)`；该结束行仅用于区间说明，跳转判定直接比较块下标，不依赖 `next_checkpoint`（后者是构建期字节阈值）。

```text
struct SortedLineCursor<'a> {
    source: &'a SourceFile,
    iter: Option<RawLineIter<'a>>, // None = 尚无游标，下次目标直接 from_line
    next_line: u64,                // iter 下一次 .next() 应返回的行号
    block: usize,                  // 当前已读目标（或游标定位点）所属检查点块下标
}

fn checkpoint_block(line: u64, index: &LineIndex) -> Option<usize> {
    if line >= index.line_count || index.checkpoints.is_empty() { return None; }
    // 等价于 binary_search 右边界；单调递增目标也可用单调查找，结果一致
    Some(index.checkpoints.partition_point(|cp| cp.line <= line) - 1)
}

impl SortedLineCursor<'_> {
    fn read_line(&mut self, target: u64) -> Option<String> {
        if target >= self.source.line_count() { return None; }
        let Some(target_block) = checkpoint_block(target, &self.source.index) else {
            return None;
        };
        let can_advance = match (&self.iter, self.block) {
            (Some(_), cur_block) => cur_block == target_block && self.next_line <= target,
            (None, _) => false,
        };
        if can_advance {
            // 同一块内：推进 next_line .. target-1 行（只 find_break，不 decode）
            while self.next_line < target {
                match self.iter.as_mut().and_then(|it| it.next()) {
                    Some((line, _)) if line == self.next_line => self.next_line += 1,
                    _ => { self.iter = None; break; } // 异常/EOF 防御：回退跳转
                }
            }
        }
        if self.iter.is_none() {
            // 首次或跨检查点：from_line 内部 locate 从目标块起点定位；不线性扫中间块
            self.iter = RawLineIter::from_line(
                &self.source.index, self.source.data(), target,
            );
            self.next_line = target;
            self.block = target_block;
        }
        let iter = self.iter.as_mut()?;
        // 此时 next_line == target；第一次 .next() 必返回 (target, target_bytes)
        match iter.next() {
            Some((line, bytes)) if line == target => {
                self.next_line = target + 1;
                self.block = target_block;
                Some(self.source.decode_line(bytes))
            }
            _ => { self.iter = None; None } // 与逐行读取 None 一致，不 panic
        }
    }
}
```

- 各类输入精确行为：
  - **同块多个目标（升序/乱序/重复）**：排序后目标升序；首次目标 1 次 `from_line`（1 次 `locate`），后续同块目标只 `next()` 推进并解码目标；同块间隔 6 ×150 只有 1 次 locate、900 次 `next()` 扫描 + 150 次 `decode_line`，重复目标只在去重后读取 1 次并 clone；乱序/降序仍先排序再按上述执行，输出按原始输入顺序回填。
  - **跨检查点/跨块稀疏**：目标块下标变化时 `iter` 重置为 `RawLineIter::from_line(target)`（内部 `locate` 从目标最近检查点定位），每块最多扫 1MiB 内前缀；不会线性扫过中间块；若目标恰为 `checkpoints[k].line`，`locate` 二分命中该检查点（`checkpoints` 按 `line` 升序，`binary_search_by_key` 的 `Ok(k)` 直接使用 `cp.offset`），从该行起点返回。
  - **目标为最后一行/末尾无换行**：`locate` 对 `line == line_count - 1` 返回最后一行起始偏移（`< data.len()`）；`from_line` 构造 `line` 为最后一行号，`.next()` 用 `find_break` 返回 `None` 时取 `data.len()` 作为行尾，仍产出 `Some((last, bytes))`；读完 `next_line = line_count`；后续无合法目标。若 `target == line_count` 或更大，直接 `None`。
  - **越界/空源/仅 BOM**：`line_count == 0` 时提前返回全 `None`；`line_count > 0` 时越界目标在排序过滤阶段标 `None`；`RawLineIter::from_line` 自身对 `from_line == line_count`/空源返回 `None`（`locate` 首检 `line >= line_count`），与 `read_physical` 相同。
  - **多个目标与检查点边界**：若当前目标恰为块 i 最后一行、下一目标为块 i+1 首行，块下标不同 → 下一目标 `from_line`（检查点精确命中，扫描 0 行）；若目标仍在块 i，则块相同顺序推进；块内从当前位置推进扫描量 `target - next_line` 行 ≤ 从块起点 locate 的 `target - cp.line` 行，故同块不重复 locate、不重扫前缀。
- 为什么该契约：调用方（预览乱序/重复索引、搜索/显示/导出升序稀疏）无需各自排序或特判；语义直接定义为逐行 `read_physical` 的批量等价，便于对拍测试；`&self` 局部游标无共享状态。
- 确定性计数断言（仅 `#[cfg(test)]`，不影响生产构建）：在 `SortedLineCursor` / `SourceFile` 测试辅助中记录 `from_line/locate` 跳转次数、顺序 `next()` 推进次数与 `decode_line` 次数（或测试专用 `read_physical_lines_with_probe` 返回统计；生产热路径不增加计数分支）。用行为断言验证：同块升序 150 目标 `jumps == 1`、`decodes == 150`、推进覆盖首尾跨度；跨 K 个不同检查点块 `jumps == K`；重复 100 次同一行只解码 1 次且 `jumps == 1`；单行 `jumps == 1, decodes == 1`；乱序/降序 150 目标与升序同统计（仅加排序开销）。不写耗时阈值。

### 决策 2：检查点感知的游标跳转（不设脆弱阈值）

- 判定规则：比较目标行所属检查点块下标与游标当前块下标（`checkpoint_block`；或对升序唯一目标单调推进下标，O(1) 均摊）；**相同则顺序 `next()` 推进，不同则 `RawLineIter::from_line(target)` 跳转**。不使用任意行差/字节阈值，因为上述比较已严格对应"顺序推进扫描量 ≤ 从块起点 locate"与"跨块跳转避免扫过中间块"的最优分界。
- 同一检查点块内：从当前游标位置顺序推进扫描 `target - next_line` 行，不劣于从块起点重新 locate 的 `target - cp.line` 行（`cp.line ≤ next_line`），且不会重扫已消费前缀。
- 跨检查点：顺序游标会扫过中间全部字节（大间隙 10M 行实测 70.36ms，逐行 locate 仅 0.12ms）；`RawLineIter::from_line` 从目标最近检查点定位最多扫描一个块内前缀（≤1MiB）再加检查点二分 `O(log C)`（C=1251 时约 11 次比较），不扫中间块。
- 实测宽间隔 7000 行 ×150 跨度 1,043,000 行约为 53 个检查点块（每块约 2–3 个目标，块内相邻目标相距 7000 行仍需顺序扫描；旧逐行每目标 locate 平均扫块内约 9.7k 行）。Phase 4 同轮实测旧逐行 `read_physical` 8.411ms → 新批次 5.897ms（1.43×，不回退），纯游标基线 7.33ms；该场景按块跳转跳过块间间隙，但块内多个目标的 7000 行间距仍必须扫描，故非 10× 场景。大间隙 2 行（1M→11M）实测 0.1072→0.1076ms（0.99×，与逐行 locate 同量级，不出现 70ms 级线性扫）。
- 跨块稀疏每行处于不同块时（如真实导出 rare 42 行跨 42 个块），每行仍需 1 次目标块内 locate（与逐行同量级），本方案只保证不慢于旧逐行 `read_physical`/`read_physical_lines`，不承诺该场景 10×；同块/多目标聚集场景达到 10× 目标。

### 决策 3：替代方案对比（为何选择核心统一批量 API）

| 方案 | 优点 | 缺陷 / 否决理由 |
|:-----|:-----|:-----|
| **选定：`SourceFile::read_physical_lines` + 内部检查点感知游标** | 单一正确性边界；调用方零逻辑；支持升序/乱序/重复/越界；同块接近顺序游标，跨块近逐行 locate，大间隙不慢；无状态无缓存；只解码目标行 | 需对 `SourceFile` 新增一个方法并调整 6 个调用点；实现与测试需覆盖完整编码/边界对拍 |
| `SourceFile::read_physical_sorted(lines)`（仅允许升序、内部单游标） | 实现最简、无排序/scatter | 预览 `read_lines_by_indices` 输入任意顺序/重复/越界无法直接使用，调用方各自排序/去重/回填易出语义漂移；且仍需自行处理大间隙跳转，否则跨块大间隙线性扫描 |
| 公开 `PhysicalLineCursor`/迭代器 API | 灵活，可逐行 seek/next | 把检查点跳转/越界/重复策略暴露给每个调用方，重复 6 处；易误用为跨请求状态或忘记跳转导致 70ms 级退化；API 面扩大且协议外更难维护 |
| 每段复用 `read_physical_window`（含扩大 `MAX_HIDDEN_GAP`） | 改动小，复用既有窗口 | 窗口必须解码隐藏行；间隔 >4 的稀疏命中仍逐段 locate；搜索/预览/导出索引不连续无法合并；gap 阈值放大带来无界解码浪费；第 6 轮已证明窗口语义只适合连续/小间隙 |
| `LineIndex` 缓存上次 locate（`Cell`/`Mutex`/`OnceLock` 或线程局部） | 连续升序调用可提速 | `SourceFile`/`LineIndex` 设计为不可变只读并共享于并发读取；引入内部可变状态/锁竞争/unsafe 或线程局部全局缓存，违反"不新增全局/跨请求缓存"；对乱序/多线程/刷新隔离有隐患；且仅修连续，不修稀疏跨段 |
| 按检查点分桶，每桶一次 locate 再扫描 | 逻辑清晰，避免重复 locate | 需要额外的"桶内多目标"集合/排序与逐桶循环，和顺序游标等价但更复杂；桶间/桶内仍需游标推进，不如游标状态机直接 |
| 调用方各自实现游标/批量逻辑 | 不改核心 API | 6 处重复且容易在编码/CRLF/UTF-16/越界/跳转阈值上漂移；无法用单一核心对拍保证一致；否决 |

### 决策 4：热路径接入与逐字段输出保持

以下逐项给出改造前/后伪码与不变量；所有调用方仍复用第 6 轮 `RenderPlan`/`TransformPlan`/`ExportSnapshot.transform_plan`（只读 `Arc`），不新增逐行编译，不改变 JSON 字段顺序与类型。

1. **`display_view.rs::Session::read_display_rows`**：

   - 先确认 `loglayer-core/src/display.rs::row_at`/`row_window` 的窗口结构：`row_window(start,count)` 仅产出 `CoreDisplayRow::Placeholder { run_start, run_len }` 或 `CoreDisplayRow::Line { physical, visual_index, hidden, fold }`，按显示索引递增；折叠占位行在显示序列中占据一个位置但不指向物理行；展开隐藏段产出的 `Line` 按物理行递增，可见 `Line` 与展开 `Line` 整体物理行严格递增且不重复（占位行可插入其前/中/后，不改变 `Line` 子序列顺序）。
   - 改造前（第 6 轮）：按窗口分组合并 ≤4 隐藏间隙的 `Line`，每组合调 `read_physical_window(start_physical, span)`（解码组内包含隐藏间隙行），再在组内按 `physical - start_physical` 取字符串，逐行格式化/渲染，组内缺失 push `None`。
   - 改造后（**删除 `MAX_HIDDEN_GAP = 4` 常量与整个分组 `while` 分支**）：一次收集整个窗口全部 `CoreDisplayRow::Line` 的物理行并一次批量读取，然后仅按 `core_rows` 顺序消费，占位行不消耗批量槽位：

```text
let core_rows = self.display.row_window(start_row, count);
let physicals: Vec<u64> = core_rows.iter()
    .filter_map(|r| match r { CoreDisplayRow::Line { physical, .. } => Some(*physical), _ => None })
    .collect();
let raws = self.source.read_physical_lines(&physicals); // 只解码实际显示/展开行
let mut line_slot = 0usize;                            // 只对 Line 递增，Placeholder 不递增
for core_row in &core_rows {
    match core_row {
        CoreDisplayRow::Placeholder { run_start, run_len } => {
            // 原样输出 metadata，不读取源文本、不消耗 line_slot
            out.push(Some(DisplayRow::FoldPlaceholder { run_start: *run_start, run_len: *run_len }));
        }
        CoreDisplayRow::Line { physical, visual_index, hidden, fold } => {
            let raw = &raws[line_slot]; line_slot += 1; // 按 Line 子序列一一对应，绝不串位
            let Some(raw) = raw else { out.push(None); continue; };
            let text = format_view_line_with_plan(raw, self.transform_plan().as_ref(), RENDER_LINE_MAX_BYTES, true);
            let (segments, row_style) = self.rendered_display_parts(*physical, &text);
            out.push(Some(DisplayRow::Line {
                index: *physical, content: text, segments, row_style,
                visual_index: *visual_index, hidden: *hidden,
                fold: fold.map(|c| FoldInfo { run_start: c.run_start, run_len: c.run_len, expanded: c.expanded }),
            }));
        }
    }
}
```

   - 映射不串位保证：`physicals` 只由 `Line` 按 `core_rows` 顺序生成，消费循环只对 `Line` 递增 `line_slot`；`Placeholder` 分支 `continue` 不消耗槽位；`Line` 的 `None` 也消耗槽位并 push `None`（与旧实现窗口条目缺失一致）。输出长度恒等于 `core_rows.len()`；占位行字段逐字段不变；`Line` 的 `index`/`content`/`segments`/`row_style`/`visual_index`/`hidden`/`fold` 原字段原值，渲染/变换仍复用同一 `RenderPlan`/`TransformPlan`。
   - **第 6 轮 `MAX_HIDDEN_GAP` 处理**：明确**移除该常量与合并分支**（仅保留在 `read_physical_window` 的连续无过滤路径，不受影响）。旧合并逻辑会把 ≤4 行隐藏间隙解码进窗口再丢弃（浪费解码且间隔 >4 仍逐组 locate）；新的批量接口直接对实际显示/展开行按升序游标读取，隐藏间隙行只被 `next()` 跳过（仅 `find_break`，不 `decode_line`、不进入 `text`/渲染/输出），彻底满足"隐藏行不被解码/渲染/输出"且不再依赖间隙阈值。保留第 6 轮测试 `read_display_rows_batches_window_across_sparse_checkpoint` 与 `display_rows_merges_small_hidden_gaps_without_changing_visible_rows`；新增窗口含占位/展开隐藏段/大间隙/交替 Placeholder 与 Line 的逐字段对拍，以及可选 `#[cfg(test)]` 解码计数断言隐藏行不触发 `decode_line`。

2. **`state.rs::Session::read_visible_lines`**：

   - 无过滤分支（`self.result.visible.is_none()`）保持现有 `read_physical_window(start, expected)`（连续 `RawLineIter` 游标，已是最优，不动）。
   - 过滤分支改造前：`for visual in start..end { let Some(physical)=visible.select(visual) else { out.push(Value::Null); continue; }; match view_line_text_with_plan(...physical..., RENDER_LINE_MAX_BYTES, true) { Some(t)=>out.push(self.rendered_line_json(physical,t)), None=>out.push(Value::Null) } }`。
   - 改造后：先按 `visual in start..end` 收集 `Vec<Option<u64>>`（保留每个 visual 的槽位；`visible.select(visual)==None` 记为 `None`），过滤出 `Some(physical)` 为 `physicals`；一次 `read_physical_lines(&physicals)` 得 `raws`；再按 visual 顺序消费：`None` 槽位/对应 `raw None` 均 `out.push(Value::Null)`；`Some(raw)` 用 `format_view_line_with_plan(raw, transform_plan, RENDER_LINE_MAX_BYTES, true)` 后 `rendered_line_json(physical, text)`。所有 visual 位置一一对应；`Value::Null` 与行对象字段（`index`/`content`/`segments`/`rowStyle`）逐字段不变；长度 `end-start` 不变，越界/无效行位置仍输出 `Value::Null`。

3. **`state.rs::Session::read_lines_by_indices`**：

   - 改造前伪码：

```text
let mut out = Vec::new();
for &idx in indices.iter().take(100) {
    if let Some(text) = view_line_text_with_plan(&self.source, self.transform_plan(), idx,
                                                   PREVIEW_LINE_MAX_BYTES /*200*/, false) {
        out.push(json!({"index": idx, "text": text}));
    }
}
out
```

   - 改造后伪码：

```text
let picked: Vec<u64> = indices.iter().take(100).copied().collect(); // 超过 100 条忽略且不读取
let raws = self.source.read_physical_lines(&picked);                 // 输入顺序=输出槽位；内部排序去重
let mut out = Vec::new();
for (idx, raw) in picked.into_iter().zip(raws) {
    if let Some(raw) = raw {
        let text = format_view_line_with_plan(&raw, self.transform_plan().as_ref(),
                                              PREVIEW_LINE_MAX_BYTES, false); // 200 字节、不追加标记、应用变换
        out.push(json!({"index": idx, "text": text}));
    } // None（越界/缺失）跳过不输出
}
out
```

   - 逐项契约：前 100 条截断（第 101 条起忽略且不读取）；输出保持输入顺序（乱序不重排）；重复索引各自产生一条输出且文本相同（批量接口对重复行只解码一次并克隆）；越界/缺失索引跳过不占输出；`PREVIEW_LINE_MAX_BYTES=200`、`mark_truncated=false`、变换计划复用不变；JSON 对象仍只有 `index`/`text` 两字段且类型/顺序不变。对拍覆盖 0/1/100/101 条、乱序、重复、越界混合、多编码/超长行。

4. **`state.rs::Session::search_results_page`**：

   - 保持 `start_rank < 0 || count <= 0 → 空`、`limit = min(count, 200)`、`end = min(start + limit, matches.count())`；`start..end` 中 `matches.select(rank)==None` 仍 `continue` 跳过不输出。
   - 改造后先按 rank 顺序收集 `select` 成功的 `(rank, physical)` 列表，一次 `read_physical_lines` 得 `raws`（与列表一一对应），再按 rank 顺序计算 `(visual, hidden)` 不变（`visible=None → (physical as i64, false)`；`Some` 包含 → `(rank_lt as i64,false)`；否则 `(-1,true)`）；内容 `raws[k]` 为 `Some(raw)` 时 `format_view_line_with_plan(..., RENDER_LINE_MAX_BYTES, true)`，为 `None` 时保持旧行为 `unwrap_or_default()` 空串；`json!({"rank": rank, "visualIndex": visual, "content": content, "hidden": hidden})` 字段值/顺序不变；200 上限、730 截断为 200 行、过滤视图隐藏标记与行数完全不变。

5. **`export_view.rs::ExportSnapshot::rows_window`**：

   - 无过滤分支保持 `read_physical_window(visual_start, expected)`、跳过 `None`、输出 `(visual_start + offset, content)` 不变。
   - 过滤分支改造前逐 `visual` `visible.select` → `view_line_text_with_plan` → 仅 `Some` 才 `out.push((physical, content))`。改造后先收集 `Some(physical)` 列表（保持 visual 顺序）并一次 `read_physical_lines`；再按原顺序：`None` 跳过（`continue`，与旧实现一致），`Some(raw)` 用快照自身 `self.transform_plan.as_ref()` 执行 `format_view_line_with_plan(..., RENDER_LINE_MAX_BYTES, true)`，`out.push((physical, content))`。`ExportSnapshot` 自身 `transform_plan`、源快照/基线校验与 `ExportError::SourceUnavailable`/IO/100000 行上限语义不变；快照创建后会话图层/源更新不影响输出。

6. **`render.rs::render_visible_rows`**：

   - 保持签名、`count==0`/`start_visual >= visible_len` 短路、每窗口只编译一次 `TransformPlan` + `RenderPlan`；先按 `start_visual..end` 计算物理行列表（`plan.visible Some` 时 `bitmap.select(visual)` 的 `Some` 才加入，`None` 跳过；`None` 时 `visual` 直接加入），一次 `source.read_physical_lines(&physicals)`；按原顺序 zip 消费：`None` 跳过，`Some(raw)` 用 `prepare_visible_line_text(&raw, &transform_plan)`（内部 `clean_and_truncate_line` 去 CR、行内 LF→空格、UTF-8 边界截断 10000 字节并追加标记，再 `transform_plan.apply`）→ `render_line_with_plan(physical, &text, &render_plan)` push `RenderedRow`。输出 `RenderedRow` 所有字段/段顺序不变；无过滤分支也从逐行 `read_physical` 改为批量游标，不逐行 locate。

### 决策 5：状态刷新、隔离、不缓存、内存有界与并发

- 批量接口完全无状态：每次调用基于当前 `self.index`/`self.data()`/`self.encoding` 即时读取，不缓存 locate 结果、行文本或字节偏移；调用结束后局部游标丢弃。
- 计划/编码/源版本变化路径保持既有语义：`CommitPlan`/`SetDecorations` 更新 `RenderPlan`/`TransformPlan`；`CommitEncoding` 重建源索引与编码；`Watch` append/rewrite/truncate 替换会话源与 `json_info`；导出使用快照自身源基线（校验失败返回 `SourceUnavailable`）。所有读取路径在调用时使用会话/快照当前 `source` 与当前计划；不存在跨请求/跨会话复用旧源游标或旧内容的可能。
- 多会话、导出快照、并发 `&self` 读取各自持有局部游标与目标切片；不新增共享可变全局/线程局部状态；`RawLineIter`/`SourceFile` 仅共享只读 mmap/内存字节，无内部可变性/unsafe/新锁。读取是同步纯 CPU 有界工作（最多输入行数 × 单行扫描），不接入取消令牌也不改变现有 watch/plan 任务取消栅栏；`cancel.rs`/watch 刷新路径不变。
- 内存边界：`read_physical_lines` 对 k 条输入分配 O(k) 的 `out`、`order`（`Vec<usize>`）与每个唯一目标行的解码 `String`（重复项再 clone；总字符量与请求行内容成正比），不按文件总行数/字节数分配、不复制整文件/整块数据；排序 O(k log k) 时间、O(k) 空间。调用方上限：`read_lines_by_indices` k ≤ 100；`search_results_page` k ≤ 200；`read_display_rows` 窗口由调用方/宿主限制（宿主 `MAX_VISIBLE_LINE_WINDOW=2000`；任意 k 为 O(k)）；`ExportSnapshot::rows_window` 默认导出窗口 1024（任意 k 为 O(k)）；`read_visible_lines` 窗口 k 为请求长度（宿主上限 2000）；`render_visible_rows` 任意 `count` 只产生 O(k) 输出与批量读取临时量，不按总行数分配。
- 最小改动与隔离边界：只允许改 `crates/loglayer-core/src/source.rs`（新增 `read_physical_lines` + 私有 `SortedLineCursor` + `#[cfg(test)]` 测试/探针）、`crates/loglayer-core/src/render.rs`（仅 `render_visible_rows` 调用点与测试）、`crates/loglayer-local/src/display_view.rs`（仅 `read_display_rows` 调用点/移除 `MAX_HIDDEN_GAP` 与测试）、`state.rs`（仅 3 个读取方法及测试）、`export_view.rs`（仅 `rows_window` 与测试）与 `docs/BENCHMARKS.md` 最小 append。不得 cover/格式化既有第 1–6 轮未提交改动（`source.rs` 已有 `LineIndexBuilder`/`open_validated`/`latest_timestamp`/ScanSource 等，`state.rs` 已私有化图层字段与计划，`render.rs` 已有预编译计划，`display_view.rs` 已有第 6 轮测试/计划访问器，`export_view.rs` 已有快照计划）；不触碰 `access.rs`/`rpc.rs`/`host.rs`/`watch.rs`/`compressed.rs`/`encoding.rs`/`layers.rs`/`stats.rs`/`text_validation.rs`/其它 OpenSpec；不 commit、不升版本、不发布、不 archive；零新增依赖、零协议/前端/字段变化。

### 决策 6：性能验收矩阵（Phase 4 同机同轮旧/新复测，不写脆弱耗时单测）

| 场景 | Phase 1 旧基线 (ms) | 验收目标 |
|:-----|-----:|:-----|
| 核心同块间隔 6 ×150 `raw_line` @1,000,000 | 15.368（另一轮 14.001） | ≥10×，≤1.54ms，期望接近游标 ~0.11ms |
| 核心同块间隔 6 ×150 @5,000,000 | 10.250 | ≥10×，≤1.03ms |
| 核心同块间隔 200 ×50 @1,000,000 | 2.618 | ≥10×，≤0.26ms |
| 核心跨检查点间隔 6 ×150 | 1.576 | ≥10×，≤0.16ms |
| 核心连续 730 `raw_line` @1,000,000 | 70.300 | ≥10×，≤7.03ms（期望 ~0.12ms） |
| 核心单行 1,000,000 / 3,000,003 | 0.0881 / 0.0922 | 不回退（与旧单行 `read_physical` 同量级，≤10% 噪声；批量分配开销不影响 locate 主导） |
| 核心重复 100 次同一行 @1,000,000 | 9.043 | ≥10×，≤0.90ms（去重后 1 次 locate+解码+clone） |
| 核心乱序 / 降序间隔 6 ×150 @1,000,000 | 13.944 / 13.836 | 各 ≥10×，≤1.39ms（排序后按升序批量） |
| 核心大间隙 2 行（1M→11M） | 0.120 | 不回退（≤测量噪声，期望 ~0.1–0.2ms；禁止线性扫 70ms 级） |
| 核心宽间隔 7000 ×150（跨度 1,043,000 行，约 53 个检查点块、每块 2–3 个目标） | 8.932 | 不回退（≤8.932ms；Phase 4 实测 8.411→5.897ms，1.43×；块内相邻目标仍需顺序扫描 7000 行间距） |
| 核心 `render_visible_rows` 无过滤 100 | 9.895 | ≥10×，≤0.99ms |
| 核心 `render_visible_rows` 过滤 100 / 730 | 9.767 / 37.358 | ≥10×，≤0.98ms / ≤3.74ms |
| 宿主 `get_search_results_page` 200 @rank 500,000 | 23.082 | ≥10×，≤2.31ms（期望 ~0.2–0.3ms） |
| 宿主 `get_search_results_page` 100 @rank 500,000 | 11.583 | ≥10×，≤1.16ms |
| 宿主 `get_search_results_page` 200 @rank 2,000,000 | 5.632 | 读定位本身 ≥10×；受 RPC 往返/序列化固定下界（实测 `ping` 0.363ms、count=0 0.389ms、200 行响应序列化约 0.3ms）绝对口径修订为 ≤0.90ms（Phase 4 实测 0.698ms，7.9×；旧实现读定位占 5.1ms，新实现读定位约 0.1ms） |
| 宿主 `get_search_results_page` 200 @rank 1,000,000（近检查点） | 1.894 | 不回退（≤1.894ms 或噪声内） |
| 宿主 `read_display_rows` 过滤 100 / 730 @visible 500,000 | 11.251 / 45.362 | ≥10×，≤1.13ms / ≤4.54ms |
| 宿主 `read_display_rows` 无过滤 100 @1,000,000 | 0.619 | 不回退（≤10% 噪声内） |
| 宿主 `read_visible_lines` 过滤 100 @visible 500,000 | 11.383 | ≥10×，≤1.14ms |
| 宿主 `read_visible_lines` 无过滤 100 @1,000,000 | 0.662 | 不回退（≤10% 噪声内） |
| 宿主 `get_lines_by_indices` 连续/间隔6 100 @1,000,000 | 10.574 / 10.600 | 各 ≥10×，≤1.06ms（期望 ~0.1–0.2ms） |
| 宿主 `get_lines_by_indices` 乱序 100 / 宽间隔50 | 9.962 / 2.806 | 不回退（乱序期望显著下降；宽间隔逐块 locate 基本持平但不回退） |
| 宿主 `export_visible_content` 过滤同块 150 行（小行隔离 fixture：17k 空行 + 150 ERROR，文件 18KB，避免快照指纹固定成本） | 13.342（Phase 1 原 1.1MB fixture 15.870 含 ~5ms 文件指纹固定开销） | ≥10×，≤1.33ms（Phase 4 实测 13.342→0.657ms，20.3×）；原 1.1MB fixture 同轮旧/新 16.442→5.826ms（2.82×，5ms 固定指纹成本主导）如实并列记录 |
| 宿主 `export_visible_content` 过滤 rare 42 行跨块 | 5.913 | 不回退（≤10% 噪声；跨不同块每行仍一次 locate，属设计上限，如实记录；Phase 4 同轮 5.846→6.131ms，+4.9% 噪声内） |
| 宿主 `get_lines_by_indices` 乱序 100（同间隔 6 集合） | 9.962 | 不回退且期望 ≥10×，≤0.996ms（批量排序去重后同块游标） |
| 宿主 `read_visible_lines` / `read_display_rows` 大间隙/宽间隔/跨块稀疏 | 见对应基线 | 不回退；跨不同块每目标一次块内 locate 与旧逐行同量级 |

Phase 4 必须用同机同轮未修改旧实现/基线副本或旧二进制与新实现分别测量上述全部场景，记录环境、命令、每轮原始值与中位数，最小追加到 `docs/BENCHMARKS.md`；不得以绝对耗时作为常规单测硬断言，不得伪造或省略未达标项。

## Risks / Trade-offs

- **[语义漂移：批量行切分/解码与 `read_physical` 不一致]** → 游标完全复用 `RawLineIter`（内部 `locate` + 同一 `find_break`）与 `SourceFile::decode_line`，不复制换行/去 CR/解码逻辑；对拍测试覆盖 UTF-8/GBK/UTF-16 LE/BE、CRLF、BOM、空/仅 BOM、末尾无换行、超长行、空行、重复/乱序/越界/空列表，逐项断言 `read_physical_lines[i] == read_physical(lines[i])`。
- **[游标/跳转 off-by-one 或 EOF 错位]** → 跳转统一走 `RawLineIter::from_line`（与逐行同源）；测试覆盖目标恰好为检查点行、检查点前后行、最后一行、`line_count`、`line_count+1`、跨多检查点与空源；批量接口始终与逐行参考逐项比较行号/字节/字符串，不依赖手工推理。
- **[大间隙/宽间隔性能退化]** → 采用检查点感知跳转（不跨块线性扫描、同块不重扫前缀）；基准显式包含 10M 行大间隙、跨约 53 块宽间隔、近检查点与块内深处位置，要求大间隙/跨块不回退（Phase 4 实测大间隙 0.1072→0.1076ms、宽间隔 8.411→5.897ms 均不回退）。
- **[移除 `MAX_HIDDEN_GAP` 改变显示行输出/隐藏行解码]** → 明确删除常量与合并分支，隐藏间隙行不进入 `physicals`、不 `decode_line`、不渲染、不输出；旧逻辑隐藏行解码本身无外部副作用，显示行结果只取决于各自源行与计划；`Placeholder`/`Line` 交错按 `core_rows` 索引独立记账（仅 `Line` 消耗批量槽位）避免串位；保留第 6 轮 `read_display_rows_batches_window_across_sparse_checkpoint`、`display_rows_merges_small_hidden_gaps_without_changing_visible_rows`，新增过滤/折叠占位/展开隐藏段/大间隙/占位交错逐字段对拍与可选 `#[cfg(test)]` 解码计数断言隐藏行不触发 `decode_line`。
- **[单行/重复/乱序的排序与分配开销回退]** → 单行仅进入一次 `from_line`（与旧 `read_physical` 同为 locate 主导，0.088ms 级），O(k) 临时分配相对 locate 可忽略；重复 100 次去重为 1 次 locate+解码后 clone（目标 ≤0.90ms）；乱序/降序排序 O(k log k)（k≤150/100/200，微秒级）后复用升序游标；Phase 4 对这些场景同机同轮记录并验证不回退。
- **[跨块稀疏导出无法达到 10× / 宿主指纹固定开销]** → 不同检查点块各目标至少需一次块内 locate（与旧逐行同量级），`ExportSnapshot::rows_window` 真实 rare 42 行同轮 5.846→6.131ms（+4.9% 噪声内，不回退）；宿主 `export_visible_content` 每次快照/前后校验会采样文件指纹（1.1MB fixture 约 5ms 固定成本），因此在原 1.1MB 同块 fixture 上同轮 16.442→5.826ms（2.82×）由固定开销主导；新增 18KB 小行隔离 fixture（17k 空行 + 150 ERROR，仍在同一 1MiB 块深处）同轮 13.342→0.657ms（20.3×）证明行窗口读取 ≥10×，两类数字在 spec/任务/BENCHMARKS 分开如实记录（不改 export 基线校验语义、不改 host.rs）。
- **[预览/搜索上限、乱序/重复/越界语义变化]** → 明确上限（100/200）、`take(100)`、跳过越界、乱序保序、重复多行、`Value::Null` vs 空串 vs 省略的既有契约；对拍测试专门覆盖超过上限截断、空列表、重复索引、乱序与越界混合。
- **[状态/计划/快照隔离回退]** → 无缓存设计使批量读取天然读取当前源；测试覆盖 `CommitPlan`/`SetDecorations`/`CommitEncoding`/watch append/rewrite/truncate 后过滤/预览/搜索/导出/渲染输出与即时参考一致，快照在会话更新后输出不变，多会话互不串扰。
- **[并发/内存无界]** → 局部游标、`&self`、无锁无内部可变性；排序/去重 scratch 与结果均 O(n)（n 为请求行数，调用方上限 100/200/730/2000），不复制整文件、不保留跨请求状态；只在目标行调用 `decode_line`。
- **[既有工作区第 1–6 轮改动被覆盖/格式化]** → 实现阶段仅最小局部 diff 编辑 `source.rs`/`render.rs`/`display_view.rs`/`state.rs`/`export_view.rs` 及对应测试；先核对 `git diff` 既有块，不改 `access.rs`/`rpc.rs`/其它 OpenSpec，不运行全仓格式化，不提交/归档/升版本。
- **[协议/前端/依赖意外变化]** → 设计不触碰 `loglayer-protocol`/生成类型/前端/`Cargo.toml`；Phase 4 运行 `npm run protocol:check` 与 `cargo check --workspace` 验证无漂移。

## Migration Plan

1. Phase 2 先写 ATDD 测试（红灯）：核心批量接口对拍/边界/多编码/跳转测试；6 个热路径旧/新等价与上限/乱序/重复/折叠/刷新/快照测试；确认接口不存在或断言失败。
2. Phase 3 实现 `read_physical_lines` 与内部游标，逐个接入 `read_display_rows`、`read_visible_lines`、`read_lines_by_indices`、`search_results_page`、`rows_window`、`render_visible_rows`，简化/移除 `MAX_HIDDEN_GAP` 合并逻辑并保持既有第 6 轮测试全绿。
3. Phase 4 运行 `cargo check --workspace`、`cargo test --workspace`、`npm run protocol:check`；同机同轮旧/新复测性能矩阵、记录原始值到 `docs/BENCHMARKS.md`；临时基准/fixture 清理；保持未提交、未归档、未升版本、未发布。

回滚策略：变更完全局限在核心批量读取与 6 个读取调用点，可按 commit/diff 整块回退到逐行 `read_physical`/窗口实现，协议与存储格式无迁移影响。

## Open Questions

- 无架构级未决问题。实现阶段唯一细节是 `read_physical_lines` 的最终命名与内部 `SortedLineCursor` 结构体是否拆为私有模块（不影响规范与调用语义），将在 Phase 3 按简洁原则确定。
