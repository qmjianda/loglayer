# Proposal

## Why

上一轮受管目录防线只校验目录组件本身（`.loglayer`/`decompressed`/`converted` 不得为符号链接），但受管目录内的**叶节点文件**仍可能被不可信工作区或同机残留预置为符号链接，导致越界读取/写入：

- 工作区持久化 `write_atomic` 使用固定临时文件名 `workspace.tmp` 并 `File::create` 跟随符号链接：在仓库中提交 `.loglayer/workspace.tmp -> ~/.bashrc`，用户打开工作区写入状态即可覆盖宿主任意可写文件（P0 类任意文件写）。
- `load_doc`/`persist_doc` 用 `fs::read_to_string` 跟随 `workspace.json`/`workspace.bak.json` 符号链接：可读取并向客户端暴露工作区外任意符合文档形状的 JSON；损坏恢复还会经 `workspace.corrupt.tmp` 符号链接覆盖外部文件。
- `compressed::prepare_in_dir` 用 `target.is_file()`（跟随符号链接）判断解压缓存是否存在：预置 `decompressed/<source_id>-<snapshot>.log` 符号链接即可让打开的 `.gz` 日志展示宿主任意外部可读文本文件内容（任意文件读泄漏）。
- `converted_metadata_for` 直接 `fs::read_to_string(<derived>.json)` 跟随转换记录符号链接读取外部 JSON。

## What Changes

- 在 `loglayer_core::managed_dir` 新增共享叶节点防线：
  - `read_managed_text(dir, file_name)`：拒绝符号链接/非普通文件，仅读取受管目录内真实普通文件。
  - `write_managed_file_atomic(dir, file_name, bytes)`：唯一临时文件名 + `create_new`（不跟随预置链接/硬链接占位）写入并同步后原子替换；目标为符号链接时仅移除链接本身，不触碰链接目标。
- `state.rs` 工作区文档读写/备份轮换/损坏隔离全部改用共享防线。
- `compressed.rs` 仅复用真实普通文件缓存条目；预置符号链接/非普通文件占位只移除链接/条目本身后重新解压。
- `text_validation.rs::converted_metadata_for` 仅读取真实普通记录文件。
- 先红后绿回归覆盖共享防线、工作区持久化、gzip 缓存（核心 + 宿主端到端）、转换记录读取。

## Capabilities

### Modified Capabilities

- `workspace-persistence`：新增「受管工作区文档叶节点不得跟随符号链接」Requirement。
- `compressed-log-reading`：新增「gzip 解压缓存条目不得复用预置符号链接」Requirement。
- `invalid-log-file-conversion`：新增「转换记录元数据读取不得跟随符号链接」Requirement。

## Impact

- 核心：`crates/loglayer-core/src/{managed_dir,compressed,text_validation}.rs`
- 宿主：`crates/loglayer-local/src/{state,host}.rs`
- 协议/前端/版本号/依赖无变化；正常工作区与正常缓存条目行为不变。
