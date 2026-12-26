# Proposal

## Why

`crates/loglayer-core/src/compressed.rs::decompress_to` 使用 `flate2::read::GzDecoder`，它只解码 gzip 流的**第一个成员**；RFC 1952 允许把多个 gzip 成员顺序拼接成单个 `.gz` 文件（日志分片追加压缩、部分工具导出都会产生），旧 Python `gzip.open` 语义会读取全部成员。当前实现会静默丢弃第一个成员之后的全部日志内容。

先红：`compressed::tests::decompresses_concatenated_gzip_members` 初始失败：两成员 `member1 line\n` + `member2 line\n` 拼接的 `.gz` 解压结果只剩 `member1 line\n`（长度 13 而非 25）。

## What Changes

- `decompress_to` 改用 `flate2::read::MultiGzDecoder`，完整解压所有串联 gzip 成员；损坏/非 gzip 数据仍返回 `InvalidData("invalid gzip: ...")` 且不残留目标/临时文件。
- 新增多成员 gzip 解压测试；既有单成员与损坏 gzip 测试继续通过。

## Capabilities

### Modified Capabilities

- `compressed-log-reading`：合法多成员 gzip 日志必须完整解压全部成员内容。

## Impact

- 核心：`crates/loglayer-core/src/compressed.rs`
- 协议/前端无变化、不改版本号。
