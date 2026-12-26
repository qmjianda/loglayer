# Proposal

## Why

`convert_log_file_snapshot` 只在创建临时输出前校验一次截止前缀 SHA-256；随后流式转换重新从源文件读取字节时不校验实际读取内容，末尾仅比对 `(device, inode)`：

- 预检通过后、流式读取前源文件被原地改写（同 inode、同长度，例如覆盖写），转换会成功发布与确认快照不一致的派生内容（`SourceChanged` 未触发）；
- 违反 `invalid-log-file-conversion`：「源文件在确认后若发生截断、替换、轮转或内容被改写，转换 MUST 拒绝过期确认且不返回派生文件」「不返回与确认不符的内容」。

先红：新增 `text_validation::tests::conversion_detects_in_place_source_change_during_streaming`：通过 `cancel_check` 回调在预检后原地改写首字节，当前转换返回 `Ok(ConversionRecord)`（期望 `Err(ConversionError::SourceChanged)`，且不残留产物）。

## What Changes

- 转换流式读取截止前缀时同步累计输入 SHA-256；读完截止前缀后（发布前）与 `snapshot.sha256` 比对，不一致立即返回 `SourceChanged`，由现有清理逻辑删除临时/派生/记录文件。
- 保留既有初始预检（fail-fast）与追加容忍语义（只读取/哈希 `cutoff_byte` 前缀，后续追加不混入、不误报）。
- 保持单次额外 SHA-256 计算，无额外文件读取/无随文件大小线性堆增长。

## Capabilities

### Modified Capabilities

- `invalid-log-file-conversion`：流式转换实际读取的前缀哈希必须与确认快照一致，否则拒绝发布。

## Impact

- 核心：`crates/loglayer-core/src/text_validation.rs`
- 协议/前端无变化、不改版本号。
