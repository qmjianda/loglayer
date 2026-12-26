# Proposal

## Why

`compressed::materialize_gzip` 对 gzip 解压失败（损坏/非 gzip）会清理目标与临时文件，但 `Session::open` 在解压成功后的失败路径没有清理已写入 `.loglayer/decompressed/<id>-<snapshot>.log` 的派生缓存：

- gzip 合法但解压内容含 NUL/二进制（`validate_log_file` 返回 invalid）时，`Session::open` 直接返回 `InvalidLog`，解压缓存文件残留；
- 请求不支持的编码时，`validate_log_file` 返回 `UnsupportedEncoding`，同样残留；
- 之后的 `SourceFile::open` 失败也会残留。

这违反 `compressed-log-reading`「打开失败不留派生/临时资源」与 `native-log-engine`「打开失败 MUST 不留下可见状态或临时资源副作用」。

先红：新增 `host::tests::valid_gzip_failing_validation_or_encoding_cleans_decompressed_cache`，初始失败：`校验失败不应残留解压缓存: [DirEntry(".../.loglayer/decompressed/d6360c16e1398196-581d6471cd18.log")]`。

## What Changes

- `Session::open` 在 `materialize_gzip` 后定义 `cleanup_read_path`（仅压缩源时删除派生缓存文件并尝试移除空的 `decompressed` 目录，非压缩路径不删除原始文件）。
- 校验失败（`Io`/`Cancelled`/`UnsupportedEncoding`/`status != "valid"`）及 `SourceFile::open` 失败时统一调用清理，保证失败后工作区无残留派生文件。

## Capabilities

### Modified Capabilities

- `compressed-log-reading`：合法 gzip 在内容校验、编码解析或源索引失败时同样必须清理解压缓存，不留派生文件。

## Impact

- 本地宿主：`crates/loglayer-local/src/state.rs`
- 协议/前端无变化、不改版本号。
