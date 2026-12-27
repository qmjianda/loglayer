# Proposal

## Why

`.gz` 日志的解压缓存键（`compressed::source_ids`）只使用源文件的 `mtime + len` 哈希生成文件名，缓存命中时直接复用已有 `.loglayer/decompressed/<id>-<snapshot>.log`：

- 源 `.gz` 被同大小内容改写并保留/恢复 mtime（同步工具、归档解包、低精度 mtime 文件系统或脚本 `touch -r` 常见）时，缓存键不变，打开 `.gz` 与工作区搜索继续返回旧解压内容，违反 `compressed-log-reading`「源文件内容变化后生成新的缓存文件」。
- 同 inode 原地改写后恢复 mtime 时只有 ctime 变化、替换文件时身份/内容变化，现有键对这些变化均不敏感。

先红证据：新增 `compressed::tests::same_size_same_mtime_content_change_rebuilds_gzip_cache` 在旧实现上复用陈旧缓存，读到 `first line` 而非 `other line`。

## What Changes

- 核心 `source.rs` 新增文件级内容采样指纹 `file_content_fingerprint`，与 `SourceFile` 的内容指纹共用同一套 ≤512KiB 全量 / 大文件头尾 + 32 窗口采样策略。
- `compressed::source_ids` 快照键改为 `mtime + len + 文件身份（Unix dev/ino/ctime，Windows creation_time）+ 内容采样指纹`，内容/身份/元数据任一变化即生成新缓存并清理旧缓存。
- 新增核心与宿主回归测试，覆盖同大小同 mtime 的 gzip 内容变化在 `materialize_gzip` 与 `open_file` 两条入口均刷新内容。

## Capabilities

### Modified Capabilities

- `compressed-log-reading`：gzip 解压缓存失效条件覆盖内容/身份变化，不再仅依赖 mtime+len。

## Impact

- 核心：`crates/loglayer-core/src/compressed.rs`、`crates/loglayer-core/src/source.rs`
- 宿主：仅新增回归测试（`crates/loglayer-local/src/host.rs`），共享 `materialize_gzip` 同时修复打开文件与工作区搜索两个调用入口。
- 无协议/前端/版本变化；缓存文件名为内部派生格式，不保留兼容性要求。
