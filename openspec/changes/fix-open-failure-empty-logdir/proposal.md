# Proposal

## Why

打开 `.gz` 失败时清理了派生缓存文件与 `.loglayer/decompressed` 目录，但仍会在工作区留下**空的 `.loglayer` 目录**，违反「打开失败无副作用、不创建工作区持久化目录」（`revisioned-workspace-state` / `compressed-log-reading` / 旧 `open_file_side_effects` 验收）：

1. 损坏/非 gzip：`materialize_gzip` 在 `prepare_in_dir` 失败后仅删除 `primary_dir`（`.loglayer/decompressed`），其父目录 `.loglayer` 保留；
2. 合法 gzip 但严格校验失败、请求未知编码或 `SourceFile::open` 失败：`Session::open` 的 `cleanup_read_path` 同样只删除 `decompressed`，留下空 `.loglayer`。

先红：既有测试增加断言后失败：
- `host::tests::corrupt_gzip_open_fails_without_residual_resources`：`解压失败不得留下空 .loglayer 目录`；
- `host::tests::valid_gzip_failing_validation_or_encoding_cleans_decompressed_cache`：`校验/编码失败不得留下空 .loglayer 目录`。

## What Changes

- `compressed::materialize_gzip`：记录 `primary_dir` 与 `.loglayer` 父目录在操作前是否存在；仅当本次新建 `decompressed` 且 `.loglayer` 原本不存在时，失败后依次删除 `decompressed` 与空 `.loglayer`（保留已有 `.loglayer` 及其内容）。
- `Session::open`：记录 `target_workspace/.loglayer` 是否已存在；`cleanup_read_path` 在删除派生文件与空 `decompressed` 后，若 `.loglayer` 为本次新建则一并 `remove_dir`（非空/原本存在则保留）。
- 更新两组 gzip 失败回归测试断言不存在空 `.loglayer`。

## Capabilities

### Modified Capabilities

- `compressed-log-reading`：损坏 gzip 与合法 gzip 打开失败均不得在工作区留下空的 `.loglayer` 目录（原本已存在的目录/文件不受影响）。

## Impact

- 核心：`crates/loglayer-core/src/compressed.rs`
- 宿主：`crates/loglayer-local/src/state.rs`；测试：`crates/loglayer-local/src/host.rs`
- 协议/前端无变化、不改版本号。
