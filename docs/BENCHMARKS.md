# LogLayer Benchmarks

This document records reproducible reference measurements. It is not a promise of fixed performance across hardware.

## Reference Environment

- Date: 2026-08-18
- Platform: Linux under WSL2
- Fixture: `large_test.log`, 1,311,409,579 bytes (1,250.66 MiB), 22,919,353 lines
- Commands were run from the repository checkout with the fixture held read-only.

## Results

### mmap Indexing

The functions in `tests/benchmarks/benchmark_indexing.py` were run against the 1.3GB fixture:

| Method | Lines indexed | Duration |
| --- | ---: | ---: |
| `current_indexing` (threaded) | 22,919,353 | 4.265 s |
| `fast_indexing` (`re.finditer`) | 22,919,353 | 2.746 s |
| `regex_all_offsets` | 22,919,353 | 7.466 s |

### ripgrep Search

The bundled Linux ripgrep binary searched the same fixture with line numbers and no color output:

| Query | Duration |
| --- | ---: |
| `ERROR` | 1.015 s |
| `FATAL` | 0.844 s |

### Time Range Filter (P0)

`tests/logs/large_test.log` only has timestamps on a fraction of its lines, so it is not a
reliable fixture for time filtering. The time-filter benchmark generates a dense fixture
(every line timestamped, one second apart):

- Fixture: `tests/logs/time_dense_test.log`, 1,272,372,658 bytes, 22,919,353 lines
- Date: 2026-12-12, same WSL2 reference environment
- Ranges: first `2024-03-07 07:37:18` – `2024-03-20 13:56:45` (~5%), then a 10% range,
  then a 1% narrow range

| Path | First filter | 10% range | 1% range |
| --- | ---: | ---: | ---: |
| Legacy per-line `strptime` (simulated) | 117.338 s | — | — |
| Block time index + prefilter | 28.374 s | 5.315 s | 0.533 s |

The P0 acceptance target is **≥4x** for the first query (10x is deferred to the
native/Wasm phase): 117.3 s → 28.4 s is about **4.1x**. An exact index has to scan
every line once, and pure-Python per-line regex/read overhead puts that floor around
25–30 s for 22.9M lines. Subsequent ranges reuse the index and only scan candidate
blocks: a 10% range is 5.3 s, and a 1% range is 0.53 s. Reaching the 10x first-query
target requires a native/Wasm scan or an explicit sorted-log fast path (P1).

Reproduce:

```bash
# Generate the dense 1.3GB fixture (once)
python3 tests/benchmarks/benchmark_time_filter.py \
  --file tests/logs/time_dense_test.log --generate 22919353

# Time index path
python3 tests/benchmarks/benchmark_time_filter.py \
  --file tests/logs/time_dense_test.log

# Legacy per-line strptime baseline
python3 tests/benchmarks/benchmark_time_filter.py \
  --file tests/logs/time_dense_test.log --legacy-strptime
```

The lightweight CI guard checks index reuse, block pruning and result parity without
the large fixture:

```bash
python3 -m pytest tests/unit/test_time_filter_performance.py -q
```

## Reproduce

The large fixture is intentionally ignored by Git. Generate one locally when needed:

```bash
python tests/benchmarks/gen_big_file.py tests/logs/large_test.log
python tests/benchmarks/benchmark_indexing.py
```

To run the lightweight CI guard without a service or large fixture:

```bash
python tests/benchmarks/benchmark_guard.py
```

The guard creates a deterministic 50,000-line fixture, emits JSON, and fails when indexing exceeds 1.0 second or searching exceeds 0.5 second. These limits are deliberately broad to catch order-of-magnitude regressions while tolerating CI variance.

## Release Gate

`tests/benchmarks/phase2_gate.py` remains the deeper manual gate. It measures the browser workflow against the 1.3GB fixture, including open, search, scrolling, and jump latency. Run it only on a machine with the required fixture, Playwright/Chromium, both services, and sufficient memory:

```bash
python tests/benchmarks/phase2_gate.py
```

Do not compare results across machines without recording the operating system, CPU, memory, fixture size, and application revision.

## Native Rust engine (rewrite branch, 2026-12-26)

新原生内核（`crates/loglayer-core` + `crates/loglayer-local`）的轻量基准，用于日常回归与非 drvfs 磁盘的 CPU 热路径对比：

- 参考环境：Linux/WSL2，本地文件 `/tmp/opencode/bench100.log`，82,057,778 bytes / 1,700,000 行（每 5 行为带时间戳行，其余为普通行）
- 复现：
  ```bash
  cargo run --release -p loglayer-core --example native_bench -- /tmp/opencode/bench100.log
  ```
- 结果（热页缓存多次运行范围，2026-12-26）：
  | 操作 | 耗时 | 说明 |
  | --- | ---: | --- |
  | 稀疏块行目录构建（含编码检测/JSON 采样） | 15.8–16.7 ms | 不保留全量行偏移，约 1MiB 检查点 |
  | 全文搜索 `ERROR`（Rayon 并行字节匹配） | 21.1–30.3 ms | 稀疏/稠密自适应行位图 |
  | 时间范围过滤（并行扫描 + 时间快路径） | 36.6–39.4 ms | 可见 56,668 行，位图占用 215,840 bytes |
- 结果缓存：以 `(源版本 generation, 编码/大小/行数, 计划哈希, engine version)` 为键，按字节预算 LRU 淘汰；命中复用 `PlanResult` 位图，不重扫文件。
- 追加更新：同一 inode 尾部追加仅扩展稀疏目录并扫描新增字节；1.3GB 正式门禁仍以独立 benchmark/nightly 任务为准。
- 说明：该结果不包含 `/mnt/d` drvfs 冷页缓存 I/O；1.3GB 正式门禁仍以独立 benchmark/nightly 任务为准，不作为此处的固定承诺。

