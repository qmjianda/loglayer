# Tasks

## 1. 基准与复现

- [x] 1.1 在 WSL 原生 ext4 `/tmp` 复制 `tests/logs/large_test.log`（1.3GB / 22,919,353 行）记录基线：`validate_log_file` 537–561ms（标量控制符过滤单项 ~388ms、堆缓冲读拷贝 ~131ms）、`SourceFile::open` 296ms、合计约 833ms > 0.5s 预算。
- [x] 1.2 新增可复现基准 `crates/loglayer-core/examples/validation_bench.rs` 并在 `docs/BENCHMARKS.md` 记录前后数据。

## 2. 实现

- [x] 2.1 `inspect_internal` 改为只读 mmap + 固定 1MiB 分块 `scan_bytes_encoding`（无整文件堆缓冲拷贝）；快照 SHA-256 直接更新映射切片。
- [x] 2.2 `scan_utf8_body` 无 writer/无输出哈希路径新增纯 ASCII 无 NUL 单趟 SSE2 统计（非 x86_64 标量回退），检测非 ASCII/NUL 返回 None 回退通用严格路径；`ScanProcessor::apply_ascii_plain` 保持全部字段与通用路径一致。

## 3. 验证

- [x] 3.1 新增 `ascii_fast_path_matches_generic_scan_outcome`（含控制符/多块/非法字节回退的行号与统计对拍）通过。
- [x] 3.2 优化后基准：`validate#0` 330ms → 预热 245–330ms（原 537–561ms），`validate+index` 433ms（原约 833ms，≤0.5s）；内存回归 validate/inspect 峰值 2.17MB→1.05MB。
- [x] 3.3 `cargo test --workspace` 136 passed、`cargo check --workspace` 无 warning、`openspec-cn validate --strict` 通过。
- [x] 3.4 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
