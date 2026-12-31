## Why

`LineIndex::locate` 每次只从最近检查点向前逐行 `find_break` 定位到目标行；当前过滤/稀疏/索引读取路径对升序物理行仍逐行调用 `read_physical`/`view_line_text`，导致同一 1MiB 块内反复重扫前缀。真实 1.3GB（22,919,353 行）实测：同块间隔 6 行取 150 行，逐行 `raw_line` 15.37ms（中位数，另一轮 14.00ms）对比单次升序 `RawLineIter::from_line` 顺序推进 0.1125ms，约 137×；宿主 `read_display_rows` 过滤视图 100 行（可见起点 500,000，物理行位于块内深处）11.25ms、`read_visible_lines` 过滤 100 行 11.38ms、`get_lines_by_indices` 100 行 10.60ms、`get_search_results_page` 200 行（rank 500,000）23.08ms、导出过滤窗口 150 行同块 15.87ms、核心 `render_visible_rows` 过滤 100/730 行 9.77/37.36ms。第 6 轮在 `read_display_rows` 加入的 ≤4 行隐藏间隙合并只是局部缓解，真正稀疏行、跨段、预览/搜索结果/导出/渲染路径仍逐行 locate。需要新增核心统一批量读取接口并接入全部热路径，在保持所有解码/过滤/占位/变换/渲染/导出语义逐字节一致的前提下消除重复前缀扫描。

## What Changes

- 在 `crates/loglayer-core/src/source.rs::SourceFile` 新增物理行批量读取接口（planning 阶段命名 `read_physical_lines(&self, lines: &[u64]) -> Vec<Option<String>>`，实现阶段可保持同名）：按输入顺序返回，每项与逐行 `read_physical(lines[i])` 完全一致；升序/重复/乱序/越界/空列表均有明确语义；内部基于局部升序游标 + 跨检查点跳转，只解码请求的唯一物理行，不复制整文件、不跨请求缓存。
- 将读取/渲染/导出热路径统一接入批量接口并保持输出逐字段/逐字节不变：`crates/loglayer-local/src/display_view.rs::Session::read_display_rows`（含无过滤/过滤/折叠占位/展开隐藏段/第 6 轮 ≤4 隐藏间隙合并逻辑；接入后可直接批量读取实际显示行并简化/移除间隙合并，但输出与既有测试完全一致）、`crates/loglayer-local/src/state.rs::read_visible_lines`（过滤分支）、`read_lines_by_indices`、`search_results_page`、`crates/loglayer-local/src/export_view.rs::ExportSnapshot::rows_window`（过滤分支）、`crates/loglayer-core/src/render.rs::render_visible_rows`。连续无过滤窗口继续复用既有 `read_physical_window`（已为顺序游标）以避免回退。
- 不新增协议命令/字段/生成类型，不改前端、不新增依赖、不改任何过滤/搜索/折叠/变换/渲染/导出/缓存语义；不升版本、不发布、不归档、不提交；不触碰既有第 1–6 轮未提交改动及 `access.rs`/`rpc.rs`/其它 OpenSpec。

## Capabilities

### New Capabilities

- `sorted-line-batch-reads`: 定义核心稀疏物理行批量读取接口的逐项等价语义（升序/降序/乱序/重复/越界/空/多编码/超行/跨检查点）、全部读取/渲染/导出热路径逐字段输出等价与状态刷新隔离、无全局/跨请求缓存与内存有界、以及可复测的性能目标与回归护栏。

### Modified Capabilities

无。

## Impact

- 核心：`crates/loglayer-core/src/source.rs`（新增批量接口与内部游标/跳转，保留 `read_physical`/`read_physical_window`/`RawLineIter` 既有语义与签名）、`crates/loglayer-core/src/render.rs`（`render_visible_rows` 改用批量接口，计划/输出/签名不变）。
- 宿主：`crates/loglayer-local/src/display_view.rs`、`state.rs`、`export_view.rs`（读取/导出窗口改用批量接口；保留第 6 轮预编译渲染/变换计划与导出快照计划语义；最小局部 diff，不格式化/覆盖既有未提交改动）。
- 测试与基准：对应 crate `#[cfg(test)]` 对拍/状态刷新/边界单测；临时基准与 fixture 放 `/tmp/opencode` 并在 Phase 1/4 结束清理；最终性能记录最小追加到 `docs/BENCHMARKS.md`。协议/前端/依赖/字段/版本无变化。
