# LogLayer Benchmarks

本文档记录可复现的参考测量；数字不是跨硬件的固定承诺。

## 参考环境

- 日期：2026-12-26
- 平台：Linux / WSL2
- 原生引擎：`crates/loglayer-core`（Rust，Rayon 并行 + 稀疏块行目录 + 自适应位图）
- 微基准 fixture：`/tmp/opencode/bench100.log`，82,057,778 bytes / 1,700,000 行（每 5 行一条带时间戳，其余为普通行）

## 原生引擎微基准

```bash
cargo run --release -p loglayer-core --example native_bench -- /tmp/opencode/bench100.log
```

热页缓存多次运行范围（2026-12-26）：

| 操作 | 耗时 | 说明 |
| --- | ---: | --- |
| 稀疏块行目录构建（含编码检测/JSON 采样） | 15.8–16.7 ms | 约 1MiB 检查点，不保存全量行偏移 |
| 全文搜索 `ERROR`（Rayon 并行字节匹配） | 21.1–30.3 ms | 结果集为行位图 |
| 时间范围过滤（并行扫描 + 时间快路径） | 36.6–39.4 ms | 可见 56,668 行，位图占用 215,840 bytes |

结果缓存以 `(源版本 generation, 编码/大小/行数, 计划哈希, engine version)` 为键，
按字节预算 LRU 淘汰；命中直接复用 `PlanResult` 位图，不重扫文件。
追加更新在同一 inode 上只扩展稀疏目录并扫描新增字节。

## 1.3GB 历史基线（已归档的 Python 实现）

以下数据来自重写前的 Python/FastAPI 实现，仅用于对比背景；源码已从主线移除：

- fixture：`large_test.log`，1,311,409,579 bytes，22,919,353 行
- mmap 行偏移索引：约 2.7–4.3 s（全量行偏移占约 183MB）
- `ripgrep` 搜索 `ERROR` / `FATAL`：约 1.0 s / 0.84 s
- 稠密时间戳 1.3GB fixture 首次时间过滤：约 28.4 s

1.3GB / 1.3GB 稠密 fixture 的原生正式基准门禁仍属后续任务；生成方法：

```bash
python3 scripts/gen_big_file.py tests/logs/large_test.log
```

## 回归检查

```bash
cargo test --workspace                 # 引擎位图/增量目录/计划/缓存/访问控制等单测
npm run e2e                            # light Playwright E2E（Rust 宿主 + Vite）
npm run e2e -- --heavy                 # heavy 1.3GB E2E（需大 fixture 与足够内存）
```
