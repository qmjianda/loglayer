## Why

后端逐行渲染与变换当前在每一行重复编译正则、规范化配置和处理 JSON（`crates/loglayer-core/src/render.rs` 的 `text_matcher`/`render_highlight`/`render_rowtint`/`render_level`/`render_json_structured`/`render_json_field_highlight`，以及 `crates/loglayer-core/src/layers.rs` 的 `transform_content` 每行对每个 TRANSFORM/REPLACE 重新 `CompiledTransform::compile`）。真实 release 基线（本机 730 行窗口，详见 `design.md`）：`render_line_content` HIGHLIGHT 字面量约 24.8ms（34µs/行，99%+ 为每行 RegexBuilder 编译）、LEVEL 默认 6 级约 135.5ms（186µs/行，编译占比 >99%）、JSON_STRUCTURED/JSONL 自动结构化约 125ms（172µs/行，其中每行 token 正则编译约 140µs）、TRANSFORM 字面量约 54ms（74µs/行，每行重新编译）；宿主 `read_display_rows` 730 行中位数：HIGHLIGHT 32.81ms、LEVEL 204.82ms、TRANSFORM 58.96ms、JSONL 139.68ms、JSONL+HIGHLIGHT 181.12ms。可见行窗口渲染应随可见行数近线性扩展，而不是把视图级配置编译成本摊到每一行。

## What Changes

- 为每个视图（会话图层状态）预编译不可变渲染计划与变换计划：解析后的 `RenderLayer` 列表及 `json_lines` 一次性编译为可复用的匹配器/样式 token/JSON 配置操作序列；`LayerSpec` 的 TRANSFORM/REPLACE/demo 变换一次性编译为有序 `CompiledTransform` 计划，逐行应用语义不变。
- 保持既有公共 core API 签名与输出逐字节兼容：`render_line_content`、`render_visible_rows`、`transform_content`、`format_view_line`（宿主）及 `lib.rs` 既有导出不破坏；新增预编译计划入口供宿主会话与窗口渲染使用；`render_visible_rows` 在一次窗口调用内只编译一次计划。
- 宿主会话（`Session`）随图层状态维护预编译计划，并在打开、`CommitPlan`、`SetDecorations`、编码切换、监视刷新（append/rewrite）等所有状态变更点同步重建；读取路径（`read_display_rows`、`read_visible_lines`、`read_lines_by_indices`、`search_results_page`、`export_view::rows_window`、`render_visible_rows`）复用计划，旧视图/旧文件/旧会话的缓存不泄漏。
- 明确不在本轮改变每行 JSON 解析次数或错误回退语义：基线 `serde_json::from_str::<Value>` 仅约 0.62µs/行，主要成本是 `JSON_STRUCTURED` token 正则/字段配置每行重复编译（约 140µs/行）；预编译后保留旧实现每个 JSON 图层各自解析的行为，不做行内/跨行 JSON 解析结果共享缓存（如未来需要须另立变更并给出独立基准与逐字段对拍）。
- 不新增外部依赖，不修改 RPC 协议/生成类型/前端 `segments`/`rowStyle` DTO，不改变任何图层匹配、变换、过滤、搜索或导出语义；不升版本号、不发布。
- 测试策略：以 `#[cfg(test)]` 旧逐行实现参考路径/黄金夹具做全类型、组合、边界与多编码逐字段对拍（含 `json_lines=true` 自动结构化与显式 JSON_STRUCTURED 的段顺序/重复输出、JSON 解析失败回退）；确定性验证计划编译复用与各变更点刷新；性能以同 fixture 真实基准复测记录（不写脆弱绝对耗时单测），验证 730/100 行窗口显著下降、计划构建开销不显著且无图层/空配置/禁用层/单行不回退、内存有界。

## Capabilities

### New Capabilities

- `render-precompile`: 定义预编译渲染/变换计划与旧逐行实现逐字段等价、视图状态同步与缓存隔离、变换与 JSON 回退语义、性能目标与回归护栏、公共 API/协议兼容与内存有界等要求。

### Modified Capabilities

无。

## Impact

- 核心：`crates/loglayer-core/src/render.rs`（渲染计划类型与预编译执行、`render_visible_rows` 窗口一次编译、保持 `render_line_content` 等既有入口）、`crates/loglayer-core/src/layers.rs`（变换计划预编译与 `transform_content` 兼容包装）、必要时 `crates/loglayer-core/src/lib.rs` 仅新增导出。
- 本地宿主：`crates/loglayer-local/src/state.rs` 与 `display_view.rs`/`export_view.rs`（`Session` 持有并刷新渲染/变换计划、读取与导出复用计划、`format_view_line` 兼容包装/带计划版本）、`crates/loglayer-local/src/host.rs` 与 `watch.rs`（仅在各图层/`json_info` 提交点同步计划，最小局部改动，不改 `access.rs`/`rpc.rs`）。
- 测试：`crates/loglayer-core/src/render.rs`/`layers.rs` 与 `crates/loglayer-local` 相关模块 `#[cfg(test)]` 对拍/刷新/隔离单测；临时性能基准与 fixture 放 `/tmp/opencode` 并在结束时清理，不提交大文件或临时脚本。
- 协议/生成类型/前端/外部依赖无变化；不触碰工作区第 1–5 轮既有未提交改动、不提交、不升版本号、不归档。
