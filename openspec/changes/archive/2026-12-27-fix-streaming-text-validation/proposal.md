# Proposal

## Why

原生 Rust 宿主接管非法日志校验/转换后，`crates/loglayer-core/src/text_validation.rs` 的 `read_file_data` 与 `convert_log_file_snapshot` 通过 `read_to_end` 把整个文件（或确认的截止前缀）一次性读入 `Vec<u8>`：

- `Session::open` / `set_file_encoding` 每次打开/切换编码都会调用 `validate_log_file`，对合法 1.3GB 日志也额外读取整个文件进堆内存，破坏 `native-log-engine` 的常驻内存预算（≤64MiB）；
- `inspect_text_file` 与 `convert_invalid_log` 同样整文件入内存，直接违反 `invalid-log-file-conversion` 规格「流式读取 / 转换 MUST 有界内存执行，内存占用不随文件大小线性增长」及「大文件分块边界」场景。

最小复现（已红，`cargo test -p loglayer-core --test streaming_validation_memory`）：32MiB 文件 `validate_log_file` 峰值堆分配 33,562,743 字节（≈文件大小），超过 12MiB 预算。

## What Changes

- 在 `text_validation.rs` 增加按固定 1MiB 分块的 `StreamScanner`（UTF-8 / UTF-16LE/BE / Windows-1252/1251 / CJK 状态机保留跨块 pending 字节或持久 decoder），替代整文件 `Vec` 读取。
- `validate_log_file` / `inspect_log_file` 只读取 ≤64KiB 样本用于探测与二进制分类，扫描与 SHA-256 均流式分块执行；打开/切换编码不再占用与文件等大的堆内存。
- `convert_log_file_snapshot` 先分块校验确认截止前缀 SHA-256，再分块流式转换输出到临时文件；取消/截断/改写/失败清理语义保持不变。
- 增补分块边界对拍测试（各编码在 1 字节/非对齐/1MiB 分块下与整段扫描输出/统计一致）与 32MiB 大文件峰值内存回归（校验/检查/转换峰值均 <12MiB）。

## Capabilities

### Modified Capabilities

- `invalid-log-file-conversion`：严格校验、检查与转换必须分块流式读取，峰值堆内存不随文件大小线性增长；跨块边界结果与整段处理一致。

## Impact

- 核心：`crates/loglayer-core/src/text_validation.rs`
- 测试：`crates/loglayer-core/tests/streaming_validation_memory.rs`、`text_validation.rs` 内分块对拍单测
- 不改协议/前端/宿主行为与版本号。
