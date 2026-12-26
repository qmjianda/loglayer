# LogLayer Benchmarks

本文档记录可复现的参考测量；数字不是跨硬件的固定承诺。

## 参考环境

- 日期：2026-12-26
- 平台：Linux / WSL2（本地 ext4 `/tmp` 文件，排除 drvfs I/O 影响）
- 原生引擎：`crates/loglayer-core`（Rust，Rayon 并行 + 稀疏块行目录 + 自适应位图 + 块时间摘要）
- 82MB 微基准 fixture：`/tmp/opencode/bench100.log`，82,057,778 bytes / 1,700,000 行（每 5 行一条带时间戳，其余为普通行）
- 1.3GB 基准 fixture（本地生成，dense timestamps）：
  `/tmp/opencode/time_dense_1300.log`，1,311,409,600 bytes / 20,490,775 行（单调递增秒级时间戳）
- 1.3GB sparse-timestamp 回归 fixture：`/tmp/opencode/large_test.log`，1,311,409,579 bytes / 22,919,353 行（1/6 行带时间戳）

## 原生引擎微基准

```bash
cargo run --release -p loglayer-core --example native_bench -- <file> [start] [end] [start2] [end2]
```

### 1.3GB dense fixture（预算对照）

命令（5% 窗口首次过滤 + 10% 窗口二次过滤）：

```bash
cargo run --release -p loglayer-core --example native_bench -- \
  /tmp/opencode/time_dense_1300.log \
  "2024-07-01 00:00:00" "2024-07-15 00:00:00" \
  "2024-09-01 00:00:00" "2024-09-25 00:00:00"
```

结果（2026-12-26，热页缓存多次运行）：

| 指标 | 结果 | 预算 |
| --- | ---: | ---: |
| 稀疏块行目录构建（mmap + 编码/JSON 采样） | 184–211 ms | ≤ 500 ms |
| 常驻匿名内存 `RssAnon`（不含 mmap 文件页） | 5.1–5.9 MiB | ≤ 64 MiB |
| 随机 100 行窗口取行 p99 | 0.15–0.17 ms | ≤ 10 ms |
| 搜索 `ERROR`（Rayon 整块字节匹配） | 约 53–55 ms | ≤ 400 ms |
| 首次时间过滤（含块摘要构建 + 5% 窗口扫描） | 455–460 ms | ≤ 1500 ms |
| 同格式二次区间过滤（复用块摘要，10% 窗口） | 46.5–46.9 ms | ≤ 100 ms |
| 可见行结果位图 | 1,209,601 / 2,073,601 行，约 2.5–2.6 MiB | 有界 |

### 1.3GB sparse fixture（搜索高命中与缺失时间戳）

`/tmp/opencode/large_test.log`，搜索 `ERROR` 命中 3,819,892 行：

| 操作 | 耗时 | 说明 |
| --- | ---: | --- |
| 稀疏目录构建 | 约 195–269 ms（热页） | 不保存全量行偏移 |
| 搜索 `ERROR`（3.8M 匹配） | 约 50–57 ms | 稠密位图 2,909,696 bytes |
| 首次时间过滤（范围外，全块摘要裁剪） | 约 484–506 ms | 摘要构建 ~481–504 ms，扫描 ~2–3 ms |
| 随机 100 行窗口 p99 | 0.18–0.26 ms | |
| `RssAnon` | 约 9.1–9.5 MiB | 含搜索结果位图 |

### 82MB fixture

| 操作 | 耗时 | 说明 |
| --- | ---: | --- |
| 稀疏目录构建 | 约 16 ms（缓存波动 16–88 ms） | 约 1MiB 检查点 |
| 搜索 `ERROR`（0 命中） | 约 4.9 ms | 整块字节匹配快路径 |
| 首次时间过滤（摘要 + 扫描） | 约 82.6 ms（摘要 43 ms） | 可见 56,668 行，位图 215,840 bytes |
| 二次区间过滤（摘要复用） | 约 40 ms（该范围命中 0 行但摘要跨区间） | |

说明：结果缓存以 `(源版本 generation, 编码/大小/行数, 计划哈希, engine version)` 为键，
按字节预算 LRU 淘汰；命中直接复用 `PlanResult` 位图，不重扫文件。
追加更新在同一 inode 上只扩展稀疏目录并扫描新增字节；块时间摘要按源版本/格式懒构建。

### 历史基线（已归档的 Python 实现）

以下数据来自重写前的 Python/FastAPI 实现，仅用于对比背景；源码已从主线移除：

- 1.3GB / 22,919,353 行：mmap 行偏移索引约 2.7–4.3 s（全量偏移约 183MB），`ripgrep` 搜索 `ERROR`/`FATAL` 约 1.0 s / 0.84 s。
- 稠密时间戳 1.3GB fixture 首次时间过滤约 28.4 s。

## 回归检查

```bash
cargo test --workspace                 # 引擎位图/增量目录/计划/时间摘要/缓存/访问控制等单测
npm run e2e                            # light Playwright E2E（Rust 宿主 + Vite）
npm run e2e -- --heavy                 # heavy 1.3GB E2E（需大 fixture 与足够内存）
```

## 性能门禁（确定性小 fixture / 1.3GB）

```bash
# CI 小 fixture 门禁（输出 JSON，任一预算超限非 0 退出）
cargo run --release --quiet -p loglayer-core --example perf_gate

# 1.3GB dense fixture 门禁（nightly/手动）
python3 scripts/gen_dense_fixture.py /tmp/opencode/time_dense_1300.log 1.3
cargo run --release --quiet -p loglayer-core --example perf_gate -- --full /tmp/opencode/time_dense_1300.log
```

- 首次小 fixture 基线 JSON 见 `docs/bench-baseline.json`；完整 1.3GB 基准对照见上文预算表。
- 统一本地验证入口：`npm run verify`（cargo test、协议校验、tsc、lint、格式、Vitest 与前端构建）。

## 打开前严格校验基准（2026-12-27）

非法日志严格校验移植进打开路径后，`Session::open` 在索引前会完整扫描一次文件。使用 `large_test.log`（1.3GB / 22,919,353 行，ASCII CRLF）复制到 WSL 原生 ext4 `/tmp` 后测量（避免 drvfs 读带宽干扰）：

```bash
cp tests/logs/large_test.log /tmp/loglayer-large-test.log
cargo run --release --quiet -p loglayer-core --example validation_bench -- /tmp/loglayer-large-test.log
```

| 阶段（预热后） | 优化前 | 优化后（只读映射 + ASCII SIMD 统计） |
| --- | ---: | ---: |
| `validate_log_file`（完整严格校验） | 537–561 ms | 245–330 ms |
| `SourceFile::open`（稀疏索引） | 296 ms | 174–181 ms（同环境波动） |
| 校验 + 索引合计（打开路径） | 约 833–857 ms | 约 433 ms（≤0.5s 预算） |
| 32MiB `validate` 峰值堆（内存回归） | 2.17 MB | 1.05 MB |

说明：WSL `/mnt/d` drvfs 顺序读带宽约 300MB/s，直接在该挂载测得的绝对耗时受读带宽影响，不代表参考环境；上表使用原生 ext4 上的同一 fixture。

- 优化点：`inspect_internal` 改用只读 mmap + 固定 1MiB 分块扫描（不再 `File::read` 拷贝整文件堆缓冲）；校验/检查无输出路径对“纯 ASCII 且无 NUL”块使用单趟 SSE2 统计换行/控制符（非 x86_64 回退标量）；非 ASCII/NUL/非法序列仍走原有严格容错路径，字段与预览逐项一致。
