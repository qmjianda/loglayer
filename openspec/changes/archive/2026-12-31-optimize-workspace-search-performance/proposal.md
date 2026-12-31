## Why

工作区搜索（`SearchWorkspace` → `search_workspace_impl`）当前在单个阻塞线程中串行遍历最多 2000 个文件，并且对每个文件先用 `SourceFile::open` 完整构建稀疏行索引、内容采样指纹，再用 `raw_lines()` 再扫描一遍做匹配；多文件工作区搜索延迟随文件数量线性累积。实测 120 个约 1.45MB 的日志文件（共 174MB）串行耗时约 377–392ms，其中打开阶段（含整文件行扫描与内容指纹）占约 55%，且 `.gz` 解压也完全串行。需要在不改变任何搜索结果语义、上限、错误处理与白名单边界的前提下，提高多文件场景吞吐。

## What Changes

- 将工作区搜索的单文件匹配改为受控并行：复用现有 `loglayer_core::parallel` 线程池与 `worker` 配置上限，按文件并行扫描，但按确定顺序归并结果。
- 为工作区搜索增加轻量扫描通道：跳过仅搜索不需要的整文件 `LineIndex` 构建与内容采样指纹计算，仅做编码检测（同样本 64KiB）与逐行切分/匹配，并复用与 `SourceFile` 相同的行切分、CR 去除、解码与行内容截断规则。
- `.gz` 仍先解压到受管缓存并按解压内容搜索；解压准备在并发下对同一规范化源身份串行化/去重（复用 `source_ids` 同一身份规则，覆盖 workspace/回退路径），避免同名缓存竞争与清理竞态，结果仍报告原始 `.gz` 路径；搜索层按前缀顺序门控 `.gz` 准备，避免早截断触发无谓解压。
- 采用滑动窗口 + FIFO 作业队列 + 共享停止标志 + 自适应首文件探测与按顺序归并：保留精确的截断判定（恰好等于上限不误报、实际超出才标记）、`max_results=0`、空查询、非法正则、跳过不可读/损坏文件的既有语义；早截断时停止后续文件派发并让已启动任务在检查点退出，避免串行不存在的扫描/解压副作用与性能回归。
- 增加后端单测（并行与串行等价、顺序/截断/上限/错误/gzip/空查询/非法正则/白名单）与可复现的多文件性能基线记录；不改协议字段、不改前端、不升版本号、不发布。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- `workspace-search`: 增加工作区搜索并行扫描、结果顺序确定性、与串行实现语义等价及资源上限/并行度约束要求（既有搜索功能与视图行为不变）。

## Impact

- 核心：`crates/loglayer-core/src/source.rs`（或相邻模块）新增与 `SourceFile` 行语义一致的轻量扫描 API；必要时复用 `encoding`/`render`/`search` 现有实现。
- 本地宿主：`crates/loglayer-local/src/host.rs` 的 `search_workspace_impl` 改为并行批处理 + 顺序归并，复用 `loglayer_core::parallel`；`.gz` 准备增加并发去重保护。
- 测试：`crates/loglayer-local/src/host.rs` 后端单测、`crates/loglayer-core` 轻量扫描与 `SourceFile` 行语义对拍测试；不修改既有测试预期。
- 协议/生成类型/前端无变化；不新增外部依赖（Rayon 已在 workspace 依赖中）；不改版本号。
