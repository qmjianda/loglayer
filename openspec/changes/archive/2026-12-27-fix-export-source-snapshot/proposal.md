# Proposal

## Why

`export_visible_content` 与 `export_logs` 仅克隆会话的 `Arc<SourceFile>` / 可见结果快照后便直接流式读取 mmap：源文件在导出前被外部替换/原地改写，或导出过程中发生变化时，旧行索引与新映射内容会混用，甚至输出旧视图内容而不报错。规范 `export-visible-view` 已要求导出一致快照并在变化时返回 `file_view_unavailable`，但 Rust 宿主未做任何源基线校验。

## What Changes

- `ExportSnapshot` 记录源文件的元数据（大小/mtime/ctime/dev/ino）与内容采样指纹基线（复用 `loglayer_core::source::file_content_fingerprint` 与 `SourceFile::content_fingerprint`），并在导出前、写出后校验。
- `export_visible_content` 与 `export_logs` 共用 `ExportSnapshot::write_export` 执行校验与流式写出；源变化返回 `RpcError::unavailable("file_view_unavailable")`，文件导出失败时清理未完成输出。
- 浏览器导出将该错误转换为可读中文提示；新增先红宿主/流式写回归与基线单测。

## Capabilities

### Modified Capabilities

- `export-visible-view`：导出前后校验源文件基线，源变化返回 `file_view_unavailable` 且不得输出/保留混合内容。

## Impact

- 本地宿主：`crates/loglayer-local/src/export_view.rs`、`host.rs`
- 核心：`crates/loglayer-core/src/source.rs` 公开共享采样指纹与快照指纹 getter
- 前端：`frontend/src/bridge_client.ts` 导出错误文案
- 无协议结构/版本号变更
