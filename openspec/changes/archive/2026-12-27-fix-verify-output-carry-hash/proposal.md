# Proposal

## Why

`crates/loglayer-core/src/text_validation.rs::verify_derived_output` 以 64KiB 块读取派生输出校验严格 UTF-8 并重算 SHA-256，但跨块多字节字符被重复计入哈希：

- 若某块末尾出现不完整 UTF-8 序列（`error_len().is_none()`），代码先把整个 chunk（含该不完整字节）`hasher.update(&chunk)`，再把尾字节存入 `carry`；
- 下一次读取把 `carry` 拼到新 chunk 前面后又整体哈希一次，导致尾字节被哈希两次，最终重算哈希与 `outcome.output_sha256` 不一致；
- 转换因此返回 `OutputInvalid("converted output hash mismatch")` 并清理产物：任何输出中多字节字符（中文、替换字符 U+FFFD/U+2400 等）跨过 65536 字节边界的合法转换都会失败。

先红：`text_validation::tests::conversion_succeeds_when_multibyte_output_crosses_verify_chunk_boundary` 初始失败：前 65535 字节 ASCII + `中\n`（或真实非法日志替换字符 U+FFFD 跨边界）的转换返回 `OutputInvalid("converted output hash mismatch")`。

## What Changes

- 重写 `verify_derived_output`：`pending` 仅保留首块 BOM 判定所需字节（<3 字节）或跨块未完成的 UTF-8 尾字节；只对已验证完整的 UTF-8 前缀做 NUL 检查与 `hasher.update`，尾字节留待下一块拼接后再校验/哈希，EOF 仍不完整则报错；每字节恰好哈希一次。
- 增补跨 64KiB 边界测试：合法多字节字符（中文）与真实非法日志替换输出（U+FFFD/U+2400）均可成功校验并输出；保留既有严格 UTF-8/无 BOM/无 NUL 校验。
- 新增 OpenSpec 变更 `fix-verify-output-carry-hash`。

## Capabilities

### Modified Capabilities

- `invalid-log-file-conversion`：派生输出完整性校验跨块边界必须每字节恰好哈希一次，多字节字符跨块不导致合法转换失败。

## Impact

- 核心：`crates/loglayer-core/src/text_validation.rs`
- 协议/前端无变化、不改版本号。
