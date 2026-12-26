# Proposal

## Why

0.5.0 的非法日志严格校验移植进 `Session::open` 后，每次打开/切换编码在索引前额外完整扫描文件，但实现存在明显性能瓶颈（WSL 原生 ext4 `/tmp` 上复制 `tests/logs/large_test.log` 1.3GB / 22,919,353 行测量，预热后）：

- `validate_log_file` 537–561ms：`File::read` 先拷贝 1.3GB 到 1MiB 堆缓冲（~131ms），再在 `scan_utf8_body` 里顺序做 `memchr(0)`、`from_utf8`、`is_ascii`、`memchr('\n')` 与逐字节标量控制符过滤（标量 `iter().filter` 单项 ~388ms）；
- 与 `SourceFile::open` 索引（296ms）合计约 833–857ms，超过 `openspec/specs/native-log-engine/spec.md`「打开文件到完整行索引可用不超过 0.5 秒」预算。

## What Changes

- `inspect_internal` 改用只读 mmap 映射文件并在固定 1MiB 分块上扫描（`scan_bytes_encoding`），不再把文件读入堆缓冲；快照 SHA-256 直接对映射切片更新；保留流式转换路径与有界堆内存。
- `scan_utf8_body` 在校验/检查（无 writer、无输出哈希）时新增纯 ASCII 无 NUL 快速路径：x86_64 SSE2 单趟统计换行/控制符并检测非 ASCII/NUL（任一命中回退通用严格路径），非 x86_64 提供等价标量回退；`ScanProcessor::apply_ascii_plain` 保持 `total_chars`/`control_count`/`current_line`/`preview`/`output_bytes` 与通用路径逐项一致。
- 新增 `crates/loglayer-core/examples/validation_bench.rs` 可复现基准与 `docs/BENCHMARKS.md` 记录；新增快速路径与通用路径对拍单测；内存回归继续通过且峰值下降。

## Capabilities

### Modified Capabilities

- `native-log-engine`：打开前严格校验不得以整文件堆拷贝或多趟标量扫描拖垮 0.5s 打开预算；纯 ASCII 快速路径与通用路径结果必须一致。

## Impact

- 核心：`crates/loglayer-core/src/text_validation.rs`
- 基准/文档：`crates/loglayer-core/examples/validation_bench.rs`、`docs/BENCHMARKS.md`
- 协议/前端无变化、不改版本号。
