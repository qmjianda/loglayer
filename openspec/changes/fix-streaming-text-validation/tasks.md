# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `crates/loglayer-core/tests/streaming_validation_memory.rs`（计数分配器 + 32MiB fixture），运行确认失败：`validate_log_file` 峰值 33,562,743 字节（≈文件大小）> 12MiB。

## 2. 实现

- [x] 2.1 `StreamScanner` 分块状态机：UTF-8（BOM/不完整多字节尾）、UTF-16LE/BE（BOM/奇数字节/高代理尾）、windows-1252/1251、CJK（持久 `encoding_rs::Decoder`，64KiB 片）。
- [x] 2.2 打开/切换编码校验与 `inspect_log_file`：头部 64KiB 样本 + 固定 1MiB 流式扫描 + 流式 SHA-256；移除 `read_to_end`。
- [x] 2.3 `convert_log_file_snapshot`：分块校验确认截止前缀 SHA-256 + 分块流式转换（保留取消/截断/改写/失败清理语义）。
- [x] 2.4 取消检查改为按绝对字节偏移节流，避免分块扫描时取消检查失效。

## 3. 验证

- [x] 3.1 分块边界对拍单测（1 字节/2/非对齐/4096/64KiB/1MiB 块，多编码 + 1MiB 边界跨块多字节与代理）与整段扫描一致。
- [x] 3.2 内存回归转绿：32MiB 文件峰值 validate≈2.1MiB、inspect≈2.1MiB、convert≈3.0MiB（预算 12MiB）。
- [x] 3.3 `cargo test --workspace`、`cargo check --workspace` 通过（无新增 warning）。
- [ ] 3.4 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
