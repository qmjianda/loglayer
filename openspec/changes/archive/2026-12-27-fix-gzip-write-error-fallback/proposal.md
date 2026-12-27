# Proposal

## Why

`compressed-log-reading` 要求 `.gz` 解压优先写工作区受管缓存，工作区缓存 I/O 不可写时回退系统临时目录；损坏/截断 gzip 才直接报错。

原生 `compressed.rs::decompress_to` 使用 `io::copy(&mut decoder, &mut out).map_err(|_| CoreError::InvalidData("invalid gzip"))`，把**输出写入失败**（磁盘满/配额/写入 I/O 错误）也统一映射为 `InvalidData("invalid gzip")`。`materialize_gzip` 仅对 `CoreError::Io` 回退临时目录，因此工作区缓存写入中途失败（如 ENOSPC）被误报为“损坏 gzip”而不回退，且目标临时文件清理后用户无法打开合法 gzip。

先红：新增核心辅助 `copy_gzip_decoded` 契约测试（初始函数不存在，编译失败）；要求解码读取失败映射 `InvalidData`、输出写入失败映射 `CoreError::Io`。

## What Changes

- 新增 `copy_gzip_decoded<R: Read, W: Write>`：解码器 `read` 失败映射 `CoreError::InvalidData("invalid gzip: ...")`；写入 `write_all`/`flush` 失败通过 `?` 保留 `CoreError::Io`。
- `decompress_to` 改用该函数逐块复制（16KiB 缓冲），不再使用无法区分方向的 `io::copy` 统一错误映射。
- 新增测试使用失败 writer 验证写入错误为 `Io`、损坏 gzip 读取错误为 `InvalidData`；既有多成员 gzip 与失败清理测试保持通过。

## Capabilities

### Modified Capabilities

- `compressed-log-reading`：gzip 解压输出写入 I/O 失败必须保留 `Io` 分类以触发系统临时目录回退，不得误判为损坏 gzip；损坏 gzip 读取失败仍为无效数据错误。

## Impact

- 核心引擎：`crates/loglayer-core/src/compressed.rs`
- 无协议/前端变化、不改版本号。
