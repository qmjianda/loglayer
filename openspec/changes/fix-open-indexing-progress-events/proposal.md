# Proposal

## Why

前端 `loading-skeletons` 约定文件索引期间展示 `IndexingOverlay`（进度环 + 百分比），该组件仅在 `indexingFileIds` 包含文件时出现，而 `indexingFileIds` 只由 `operationStarted(fileId, "indexing")` 事件驱动。原生 Rust 宿主 `OpenFile` 直接执行 `Session::open` 后提交 `FileLoaded`，从未发出 `operationStarted("indexing")`、`operationProgress` 或失败时的 `operationError`：

- 大文件严格校验/建索引期间只有骨架屏，无进度环/百分比，`IndexingOverlay` 在生产路径成为死代码；
- 前端 `indexingFileIdsRef` 永远为空，索引期间忽略 `pipelineFinished` 的防护也无法生效。

先红：新增宿主 `open_file_emits_indexing_progress_and_failure_error`，初始打开成功事件中缺少 `operationStarted(indexing)`（且失败路径无 `operationError`）。

## What Changes

- `text_validation` 新增 `validate_log_file_with_progress(path, requested_encoding, progress)`：主编码扫描按字节块上报 0..100 进度（快速合法映射到 85%，完整校验路径映射 85%..95%），既有 `validate_log_file` 委托且不带回调；`inspect_internal`/`scan_bytes_encoding` 透传内部进度回调，候选编码重扫不上报。
- `Session` 新增 `open_with_progress(..., progress)`：使用带进度校验并在 `SourceFile` 索引完成后上报 100%；既有 `Session::open` 委托无回调。
- 宿主 `OpenFile` 在参数/白名单校验通过后创建 `ProgressEmitter("indexing")` 发出 `operationStarted`，校验/索引进度经 `operationProgress` 节流上报；成功提交 `CommitOpen` 发 `FileLoaded`（进度已到 100%）；打开失败/取消/过期提交（含 `CommitOpen` 失败分支）发 `operationError(indexing)` 以便前端清除 `indexingFileIds`。
- 不改变校验结果、索引语义、取消语义或对非法日志的检查行为。

## Capabilities

### Modified Capabilities

- `loading-skeletons`：文件打开/索引阶段必须通过 `operationStarted/Progress/Error("indexing")` 驱动索引进度环与失败清理。

## Impact

- 核心：`crates/loglayer-core/src/text_validation.rs`
- 本地宿主：`crates/loglayer-local/src/state.rs`、`crates/loglayer-local/src/host.rs`
- 协议/前端无结构变化、不改版本号。
