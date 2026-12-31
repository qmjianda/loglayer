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

## 工作区搜索性能优化（2026-12-31）

环境：WSL2 Linux，`/tmp/opencode` 位于 `/dev/sdd` ext4；Intel Core i5-13400（16 逻辑线程），11GiB 内存；`rustc 1.101.0`；`cargo build --release -p loglayer-local`；测量驱动为临时 Node WebSocket 客户端（与 `scripts/smoke.mjs` 相同的 `/rpc` 帧协议），启动 release 宿主后绑定 `ws://127.0.0.1:<port>/rpc`，依次调用 `set_worker_config` 与 `search_workspace`，记录 `durationMs` 与 RPC 往返耗时；驱动与临时 fixture 已清理。

Fixture 生成（`/tmp/opencode/wsperf`，确定性随机种子，不提交大文件）：

- `normal/`：120 个普通日志文件，每文件 20,000 行、约 1.45MB，共 174MB；每行约 2% 概率包含 `ERROR`（约 48,187 条匹配）。
- `mixed/`：90 个普通日志文件 + 30 个 `.log.gz`（每个解压后 20,000 行、约 1.45MB），共 120 文件、134MB；同样约 2% `ERROR`。
- `second/`：30 个普通文件（43MB）。按宿主 `read_dir` 顺序，第 1 个文件无匹配、第 2 个文件在前 10 行内有 2 条 `ERROR`、其余无匹配。

```python
# fixture 核心（完整脚本临时运行后已删除；每个文件 20,000 行）
import gzip, os, random
os.makedirs('/tmp/opencode/wsperf/normal', exist_ok=True)
for i in range(120):
    rnd = random.Random(1000 + i)
    lines = []
    for j in range(20000):
        if rnd.random() < 0.02:
            lines.append(f'2026-12-31 10:{j%60:02d}:{j%60:02d} ERROR worker-{i} request={j} needle found in file {i} line {j}\n')
        else:
            lines.append(f'2026-12-31 10:{j%60:02d}:{j%60:02d} INFO worker-{i} request={j} processed ok latency={j%500}ms\n')
    open(f'/tmp/opencode/wsperf/normal/file_{i:03d}.log', 'w', encoding='utf-8').write(''.join(lines))
# mixed: 前 90 个普通文件 + 后 30 个 gzip.open(..., 'wt', compresslevel=6) 文件
```

测量命令（构建 release 宿主并使用临时 `/rpc` 驱动）：

```bash
cargo build --release -p loglayer-local
# 启动 target/release/loglayer --no-browser --port <port>，经 /rpc 调用：
#   { kind: "set_worker_config", maxWorkers: 1 | 4 | 16 }
#   { kind: "search_workspace", root, query, regex: false, caseSensitive: true, wholeWord: false, maxResults }
```

优化前基线（Phase 1 复刻旧串行核心循环，`SourceFile::open + raw_lines`，120 文件 / 174MB）：

- 全文件无截断遍历（48,187 匹配）：376–392ms；其中 `SourceFile::open` 约 208–214ms（55%），`raw_lines` 匹配约 166–175ms。
- 查询 `ERROR`、`max_results=5000` 串行提前截断：约 39ms。
- `max_results=1` / `200` 首文件即截断：约 1.76–1.78ms / 2.45–2.51ms。
- 第二文件 `max_results=1` 截断：约 4.73–5.01ms。

优化后宿主完整 RPC 路径（每项预热后多次运行；宿主默认 `main.rs` 配置 worker=4；早截断项为 30–50 次平均，全量项为 3 次平均）：

| 场景 | worker=1 avg | worker=4（默认）avg | worker=16 avg | 结果校验 |
| --- | ---: | ---: | ---: | --- |
| `normal` 全无匹配 `NO_SUCH_TOKEN_XYZ` max=5000 | 156.3ms | 88.5ms | 62.4ms | total=0 truncated=false |
| `normal` `ERROR` max=5000 | 24.8ms | 15.8ms | 17.7ms | total=5000 truncated=true files=13 |
| `normal` `ERROR` max=200（首文件早截断） | 1.48ms | 1.50ms | 1.89ms | total=200 truncated=true files=1 |
| `normal` `ERROR` max=1（首文件早截断） | 0.60ms | 0.57ms | 1.00ms | total=1 truncated=true files=1 |
| `second` `ERROR` max=1（第二文件早截断） | 1.97ms | 2.15ms | 2.57ms | total=1 truncated=true，命中第 2 文件 |
| `mixed` 全无匹配冷缓存（删除 `.loglayer` 后首次） | 258.1ms | 149.5ms | 116.7ms | total=0，30 个 `.gz` 解压 |
| `mixed` 全无匹配热缓存 | 173.3ms | 119.3ms | 100.5ms | total=0，复用解压缓存 |
| `mixed` `ERROR` max=5000 热缓存 | 26.3ms | 20.5ms | 21.8ms | total=5000 truncated=true files=13 |

说明：
- 优化后 `worker=1` 即轻量扫描串行路径，已去掉 `LineIndex` 构建与内容指纹（`normal` 全无匹配 156ms vs 优化前 376–392ms）；w=4/16 进一步并行扫描。
- 早截断 `max_results=1/200` 与第二文件截断均优于优化前串行基线，且首文件早截断不触发后续 `.gz` 缓存写入（由宿主单测验证）。
- `mixed` 的 `.gz` 准备按枚举前缀门控以避免早截断副作用，并受同源弱引用锁保护；冷缓存耗时包含首次解压，热缓存复用 `.loglayer/decompressed`。
- 单测不写绝对耗时断言；上表为同机参考数字，受页缓存/CPU 调度波动影响。

## 图层统计性能优化（2026-12-31）

环境：WSL Linux，Intel Core i5-13400（16 逻辑线程），内存 11GiB，release 构建，`/tmp/opencode/large_test.log` 1.3GB / 22,919,353 行，宿主默认 worker=4。测量后临时 benchmark/驱动已清理（不入库）。

### 核心 `compute_layer_stats` 并行与串行（临时独立 Cargo 项目，path 依赖 `loglayer-core`）

| 场景 | worker=1 avg（2 次原始值） | worker=4 avg（2 次原始值） | worker=16 avg（2 次原始值） | w4 相对 w1 / Phase1 基线 | w16 相对 w1 / Phase1 基线 |
| --- | ---: | ---: | ---: | ---: | ---: |
| HIGHLIGHT `ERROR` | 2969.1ms（2984.8/2953.3） | 1033.1ms（1032.4/1033.9） | 791.9ms（789.1/794.6） | 2.87× / 2.87× | 3.75× / 3.74× |
| FILTER+LEVEL+HIGHLIGHT+search | 4963.0ms（4957.4/4968.7） | 2135.8ms（2094.8/2176.8） | 1738.0ms（1711.1/1765.0） | 2.32× / 2.28× | 2.86× / 2.80× |
| 全无匹配 | 2853.0ms（2849.4/2856.6） | 996.6ms（982.4/1010.8） | 805.1ms（783.9/826.4） | 2.86× / 2.84× | 3.54× / 3.52× |

- 三场景 worker=1/4/16 结果逐字段相等（counts：HIGHLIGHT 3,819,892；四 matcher 场景各 3,819,892；全无匹配 0），与 Phase 1 单线程基线（2961.3 / 4869.3 / 2834.3ms）一致。
- 取消检查开销（worker=1，全无匹配单次）：带 `CancelToken` 2855.4ms vs 无令牌 2862.9ms（-0.26%，噪声内）。
- 取消检查间隔 1024 行 + 块入口检查未导致 worker=1 回退；同轮基线波动约 1% 内。

### 小文件/单块回归（同机同轮旧串行实现 vs 新 worker=1；2 轮预热 + 10 轮，中位数/均值）

| fixture | 旧串行中位数 | 新 worker=1 中位数 | 中位数变化 | 均值变化 | 带取消令牌中位数 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 256KB 单块（6,355 行） | 1.658ms | 1.687ms | +1.8% | +1.7% | 1.711ms（+3.2%） |
| 4MB 多块（101,681 行） | 19.671ms | 19.562ms | -0.6% | -0.5% | 19.343ms（-1.7%） |

- 两者均在 ≤10% 噪声容忍内；`tasks.is_empty()` 由核心单测验证不触发 `parallel::install`。

### 宿主 RPC 路径快速切换（release `loglayer`，临时 Node WebSocket 驱动）

- CPU 采集：Linux `/proc/<pid>/stat` 的 `utime + stime` 字段（USER_HZ=100，10ms tick）换算为毫秒，范围为整个宿主进程（含 Rayon worker 线程，因此并行单次统计 CPU 会是墙钟的约 4 倍）。
- 同轮单次最新视图基线（HIGHLIGHT `ERROR`，3 次）：统计墙钟 1066.2 / 1013.8 / 1027.6ms；宿主 CPU 3990 / 4070 / 4090ms，中位数 **4070ms**。
- 连续快速 4 次 `apply_view`（`ERROR`→`Database`→`INFO`→`WARNING`）：4 次 ack 耗时 `[12, 45.9, 46.9, 44.1]ms`（合计 148.8ms）；首个请求到最终 `StatsFinished` 1121.8ms；期间 `StatsFinished` 事件数 **1**（仅 `b3`，count=3,819,892，payload 与单独执行 `WARNING` 视图逐字段相等）；宿主进程 CPU 截至最终事件 **4440ms**、再等 400ms 仍 4440ms，相对同轮单次基线 **1.09×**（改造前基线为连续 4 次仅发 1 条事件但 CPU 13040ms、约单次 4.3×）。
- 打开 1.3GB 文件 472.4ms；打开路径本身不发布 `statsFinished`（既有语义未变）。

## 打开路径单趟校验+索引性能优化（2026-12-31）

环境：WSL2 Linux，`/tmp/opencode` 位于 `/dev/sdd` ext4；Intel Core i5-13400（16 逻辑线程），11GiB 内存；`rustc 1.101.0`；release 构建；系统页缓存已预热（每个 fixture 先执行 1 次旧路径与 1 次新路径预热，再交替测量 5 轮，记录全部原始值；无冷缓存场景）。旧路径为 `validate_log_file + SourceFile::open + encoding_source` 覆盖，新路径为 `SourceFile::open_validated`（`crates/loglayer-core` 临时 benchmark example，运行后已删除，不入库；同进程同轮交替测量）。

Fixture（`/tmp/opencode/phase2_fixtures` 与既有 `/tmp/opencode/large_test.log`；临时生成脚本/fixture 已清理）：

- `/tmp/opencode/large_test.log`：1,311,409,579 字节、22,919,353 行，ASCII CRLF。
- `ascii_lf_256k.log` 262,140 字节、`ascii_lf_4m.log` 4,194,240 字节、`ascii_crlf_4m.log` 4,194,220 字节。
- `utf8_cjk_8m.log` 8,388,604 字节、`gbk_8m.log` 8,388,600 字节、`utf16le_8m.log` 8,206,202 字节、`win1252_8m.log` 8,388,598 字节。
- `invalid_utf8_8m.log` 8,383,401 字节（约 1% 行含 `\x81`；auto 检测得到合法替代编码 Windows-1252，显式 `utf-8` 路径为非法）；`binary_8m.bin` 8,388,608 字节（`GIF87a` 签名 + 高控制/非法字节）。

测量命令（临时 example）：

```bash
cargo build --release -p loglayer-core --example _phase2_open_bench
target/release/examples/_phase2_open_bench /tmp/opencode/large_test.log none 5
target/release/examples/_phase2_open_bench /tmp/opencode/phase2_fixtures/<fixture> none 5
target/release/examples/_phase2_open_bench /tmp/opencode/phase2_fixtures/invalid_utf8_8m.log utf-8 5
```

| fixture / requested | 旧中位数 | 新中位数 | 变化 | 旧原始值 (ms) | 新原始值 (ms) |
| --- | ---: | ---: | ---: | --- | --- |
| 1.3GB ASCII CRLF / auto | 409.134ms | 269.475ms | **-34.1%** | 406.41, 407.71, 409.13, 411.23, 419.63 | 267.42, 267.51, 269.48, 271.98, 272.52 |
| ASCII LF 256KB / auto | 0.847ms | 0.831ms | -1.9% | 0.841, 0.846, 0.847, 0.849, 0.868 | 0.818, 0.823, 0.831, 0.833, 0.847 |
| ASCII LF 4MB / auto | 2.804ms | 2.498ms | -10.9% | 2.773, 2.788, 2.804, 2.830, 2.835 | 2.412, 2.468, 2.498, 2.520, 2.535 |
| ASCII CRLF 4MB / auto | 2.849ms | 2.428ms | -14.8% | 2.700, 2.758, 2.849, 2.862, 2.976 | 2.401, 2.426, 2.428, 2.519, 2.529 |
| UTF-8 CJK 8MB / auto | 10.737ms | 10.032ms | -6.6% | 10.667, 10.737, 10.737, 10.904, 10.909 | 9.941, 9.968, 10.032, 10.115, 10.224 |
| GBK 8MB / auto | 25.203ms | 25.288ms | +0.3% | 25.138, 25.161, 25.203, 25.563, 25.615 | 25.274, 25.280, 25.288, 25.369, 25.558 |
| UTF-16 LE BOM 8MB / auto | 16.542ms | 16.242ms | -1.8% | 16.341, 16.506, 16.542, 16.844, 16.957 | 16.037, 16.119, 16.242, 16.372, 16.415 |
| Windows-1252 8MB / auto | 20.815ms | 20.420ms | -1.9% | 20.468, 20.537, 20.815, 21.062, 21.085 | 20.237, 20.393, 20.420, 20.445, 26.868 |
| 非法 UTF-8 8MB / auto（替代 Win-1252 valid） | 23.469ms | 23.685ms | +0.9% | 23.423, 23.443, 23.469, 23.520, 23.586 | 23.444, 23.475, 23.685, 23.751, 23.847 |
| 非法 UTF-8 8MB / 显式 utf-8（quick→full） | 88.622ms | 89.017ms | +0.4% | 87.990, 88.466, 88.622, 88.864, 89.258 | 88.828, 88.921, 89.017, 89.484, 89.544 |
| 二进制 8MB（GIF87a） / auto | 172.842ms | 172.658ms | -0.1% | 172.299, 172.755, 172.842, 172.966, 173.788 | 171.758, 172.307, 172.658, 173.360, 174.056 |

说明：
- 新路径在测量前对所有成功用例与旧路径逐项断言 `line_count`、`encoding`、`encoding_source`、`content_fingerprint` 与 `index.checkpoints` 相等；逐字段/逐检查点对拍及错误/进度/取消/清理由 `cargo test --workspace` 单测覆盖（含 KEYS：空/仅 BOM、阈值 ±1、同一 16B 向量多换行、CJK 跨 1MiB 块、gzip 清理、SetFileEncoding 回滚、只读 inspect 观察者计数为 0）。
- 1.3GB ASCII 单趟路径中位数相对旧双趟下降 **34.1%**（≥25% 目标）；小文件与所有回退路径（GBK/UTF-16/Windows-1252/auto 替代/显式非法 UTF-8/二进制）中位数变化均在 ±10% 噪声内；UTF-8 CJK 慢路径观察者同样无需回退双趟且略有收益；只读 `inspect_log_file` 不构建 `LineIndex`（线程局部测试观察者计数为 0，转换/strings 同为 0）。


## 最新时间戳并行扫描性能优化（2026-12-31）

环境：WSL Linux，`/tmp/opencode` 位于 `/dev/sdd` ext4；Intel Core i5-13400（16 逻辑线程，宿主默认 worker=4），内存 11GiB；`rustc 1.101.0`；release 构建；`/tmp/opencode/large_test.log` 1,311,409,579 字节 / 22,919,353 行 / UTF-8（标准空格时间戳约每 6 行一个），系统页缓存已预热。临时基准程序 `/tmp/opencode/bench_latest2`（path 依赖 `loglayer-core`，旧实现为临时程序内复刻的 `raw_lines + decode_cow + parse_time_for_filter("auto")` 单线程循环；新实现为 `SourceFile::latest_timestamp()`）、临时 fixture `/tmp/opencode/benchfix/*` 与宿主 RPC 驱动 `/tmp/opencode/bench_apply_view2.mjs` 已清理，不入库。

### 1.3GB `latest_timestamp()` 冷调用（同轮旧/新，3 轮原始值与中位数）

命令：`/tmp/opencode/bench_latest2/target/release/bench_latest2 large /tmp/opencode/large_test.log 3`

| 实现 | 原始值 (ms) | 中位数 (ms) | 相对旧基线加速 | 结果/缓存 |
| --- | --- | ---: | ---: | --- |
| 旧串行（目标基线） | 3081.3 / 3130.6 / 3093.7 | 3093.7 | 1.00× | `Some(2026-01-29T20:52:59)` |
| 新 `worker=1` | 3049.8 / 3048.2 / 3041.4 | 3048.2 | 1.015×（-1.5%） | 结果一致；二次调用缓存 0.0000ms |
| 新 `worker=4` | 833.4 / 830.5 / 823.4 | 830.5 | **3.73×** | 结果一致；二次调用缓存 0.0001ms |
| 新 `worker=16` | 430.6 / 429.9 / 440.1 | 430.6 | **7.18×** | 结果一致；二次调用缓存 0.0001ms |

- 验收目标 `worker=4` ≥2.0×、`worker=16` ≥3.0×、`worker=1` 不回退（≤10% 噪声）全部达成；Phase 1 单线程基线（2967.8 / 3311.8 / 3291.6 / 3323.8ms）与本轮旧串行基线一致。
- 同文件 worker=1/4/16 与旧串行结果逐字段相同；空/仅 BOM/无时间戳/非法日期/多格式/GBK/UTF-16/BOM/CRLF/超长行/跨 1MiB 块边界由 `cargo test --workspace` 单测对拍覆盖。

### 核心 `compute_plan` RELATIVE_TIME_FILTER latest（worker=4，3 轮）

命令：`/tmp/opencode/bench_latest2/target/release/bench_latest2 plan /tmp/opencode/large_test.log 3 4`

| 场景 | 原始值 (ms) | 中位数 (ms) | 说明 |
| --- | --- | ---: | --- |
| 冷缓存（新建源首次 apply plan） | 1737.9 / 1700.1 / 1686.8 | 1700.1 | 可见行 3,079,156；Phase 1 旧冷基线 3793.9 / 3813.2 / 3816.0ms |
| 热缓存（latest 已缓存，逐行相对时间过滤） | 851.5 / 847.6 / 829.8 | 847.6 | 可见行 3,079,156（`latest` 命中 `OnceLock`，仍逐行过滤） |

### 宿主完整 RPC 路径（release `target/release/loglayer`，默认 worker=4，临时 Node WebSocket 驱动）

步骤：启动宿主后 `open_file` 1.3GB 文件，再 `apply_view` `RELATIVE_TIME_FILTER {anchor:"latest", unit:"hours", value:1, exclude_older:true}` 冷调用一次、同配置热调用一次；3 轮新建 fileId 复测。

| 指标 | 原始值 (ms) | 中位数 (ms) | Phase 1 旧基线 |
| --- | --- | ---: | --- |
| `open_file` | 328.9 / 284.3 / 282.9 | 284.3 | 448.3ms（含 mmap/索引/指纹，受页缓存波动） |
| `apply_view` RELATIVE latest 冷 | 1753.3 / 1960.6 / 1767.9 | 1767.9 | 3888.0ms（约 **2.20×**） |
| `apply_view` RELATIVE latest 热 | 43.1 / 43.2 / 41.0 | 43.1 | 41.4ms（计划缓存路径不变，噪声内） |

### 小文件/单块/缺时间戳回归（worker=1 相对旧串行，11 轮原始值）

命令：`bench_latest2 small <fixture> 11`（旧串行为同程序单线程参考循环；新为 `configure_worker_limit(1)` 下 `latest_timestamp()`）。

| fixture | 大小/行数 | 旧中位数 | 新 w1 中位数 | 变化 | 旧原始值 (ms) | 新原始值 (ms) |
| --- | --- | ---: | ---: | ---: | --- | --- |
| 256KB 单块 | 262,174B / 6,084 行 | 0.695ms | 0.680ms | -2.2% | 0.723, 0.705, 0.707, 0.695, 0.695, 0.691, 0.774, 0.699, 0.686, 0.691, 0.676 | 0.693, 0.726, 0.690, 0.680, 0.655, 0.675, 0.722, 0.662, 0.701, 0.670, 0.678 |
| 4MB 多块 | 4,194,326B / 93,454 行 | 11.095ms | 10.743ms | -3.2% | 11.396, 11.043, 11.141, 11.029, 10.964, 11.095, 10.994, 11.035, 11.533, 11.126, 11.246 | 10.669, 10.680, 10.743, 10.735, 10.710, 10.628, 10.835, 10.889, 11.111, 10.966, 10.895 |
| 4MB 无时间戳 | 4,194,333B / 97,801 行 | 10.784ms | 10.552ms | -2.2% | 10.784, 10.974, 10.497, 10.844, 10.666, 10.638, 10.758, 10.546, 10.814, 10.798, 10.798 | 10.647, 10.674, 10.378, 10.587, 10.393, 10.507, 10.552, 10.549, 10.594, 10.885, 10.484 |
| 空文件 | 0B / 0 行 | ~0.000ms | ~0.000ms | 噪声内 | 0.000153, 0.000088, ... | 0.000454, 0.000174, ... |
| 仅 UTF-8 BOM | 3B / 0 行 | ~0.000ms | ~0.000ms | 噪声内 | 0.000142, 0.000131, ... | 0.000365, 0.000236, ... |

- 256KB（`ranges.len()==1` 直接顺序）、4MB 多块与 4MB 全行无时间戳（每行仍逐行解码/解析，未改变 `parse_time_for_filter`）均在 ±3.2% 内，满足 ≤10% 噪声/≤5ms 目标；空/仅 BOM 直接短路返回 `None`。

### `open_incremental` 后缀扫描计数与性能复测

- 计数证据（`#[cfg(test)]` 最小行计数探针）：单测 `latest_timestamp_incremental_scan_count_proves_suffix_only` 使用 60,000 行（>2MiB，跨 3 个稀疏块）旧源缓存已初始化后追加 2 行；`open_incremental` 记录 `from_line == 60000`、实际解码/解析行数 `scanned == 2`（`newer.line_count()==60002`，断言 `scanned * 10 < line_count`），结果与 `serial_latest_timestamp_from` 及全量重扫参考逐字段一致；缓存命中不重复扫描。行为对拍单测 `open_incremental_latest_timestamp_matches_serial_suffix_scan_across_cases` 覆盖追加新行/更早/补全无尾换行末行/仅换行/旧缓存未初始化/旧结果 None/截断与重写重建。
- 性能复测（8MB / 186,580 行 fixture，5 轮，`bench_latest2 incremental /tmp/opencode/benchfix/incr_8m.log 5`）：`open_incremental` 中位数 3.349ms（3.305/3.349/3.524/3.340/3.351ms），旧后缀参考扫描 0.001ms（2 行），全量打开 3.138ms，全量重扫 22.049ms；`open_incremental` 结果为 `2026-02-01 00:00:02`，未触发全量 22ms 扫描。

说明：单测不写绝对耗时断言；以上性能验收使用真实基准原始数字记录，受页缓存/CPU 调度波动影响。

## 编码归一化/逐行解码热路径性能优化（2026-12-31）

环境：WSL Linux，`/tmp/opencode` 位于 `/dev/sdd` ext4；Intel Core i5-13400（16 逻辑线程），内存 11GiB；`rustc 1.101.0`；release 构建；`/tmp/opencode/large_test.log` 1,311,409,579 字节 / 22,919,353 行 / UTF-8（页缓存预热）。临时基准程序 `/tmp/opencode/bench_encoding`（path 依赖 `loglayer-core`，内置旧 `alias_key`/trim/decode 参考循环与计数 `GlobalAlloc`）、临时 fixture 与脚本已清理，不入库。旧基线取 Phase 1 同机同文件测量（见 `openspec/changes/optimize-encoding-normalization-hotpath/design.md`）；新基线为方案 B（ASCII 零分配规范化 + canonical 直接分派）实现后的同轮复测。未触发 `SourceFile` 私有 `encoding_kind` 缓存条件门，`source.rs` 未改动。

### 1.3GB `SourceFile::decode_cow` 全量遍历（3 轮原始值与中位数）

命令：`/tmp/opencode/bench_encoding/target/release/bench_encoding /tmp/opencode/large_test.log`

| 实现 | 原始值 (ms) | 中位数 (ms) | 相对旧基线加速 |
| --- | --- | ---: | ---: |
| 旧实现（Phase 1 基线） | 2491.3 / 2449.4 / 2461.0 | 2461.0 | 1.00× |
| 新实现（方案 B + canonical 分派） | 695.1 / 702.8 / 741.3 | 702.8 | **3.50×** |
| 直接基线对照（同轮 `\n` 切分 + 去尾 `\r` + `from_utf8_lossy`） | 802.3 / 810.0 / 810.8 | 810.0 | 参照（Phase 1 同口径 807.3ms） |

- 验收目标 ≥2×（中位数 ≤1230ms）达成（实际 3.50×）；每行遍历行数 22,919,353、输出字节 sink 与旧实现一致（1,265,570,873）。
- 小 fixture 100k 行（UTF-8/GBK/UTF-16 固定行循环，每编码 2 轮；旧 = 同程序旧 `alias_key`+trim/decode 参考循环，新 = `SourceFile::decode_cow`）：

| fixture（100k 行） | 旧原始值 (ms) | 旧中位数 | 新原始值 (ms) | 新中位数 | 变化 |
| --- | --- | ---: | --- | ---: | ---: |
| UTF-8 CRLF | 8.668 / 8.225 | 8.447 | 2.418 / 2.364 | 2.391 | -71.7%（约 3.53×） |
| GBK CRLF | 10.278 / 10.579 | 10.429 | 5.044 / 5.117 | 5.081 | -51.3%（约 2.05×） |
| UTF-16 LE CRLF | 14.054 / 14.904 | 14.479 | 6.478 / 6.608 | 6.543 | -54.8%（约 2.21×） |
| UTF-16 BE CRLF | 13.910 / 14.192 | 14.051 | 6.358 / 6.434 | 6.396 | -54.5%（约 2.20×） |

- 小 fixture 与 GBK/UTF-16 均无回退且明显下降；UTF-8 100k 行与 Phase 1 基线 9.7–9.8ms 同量级对照一致。

### 单调用微基准与分配计数（1,000,000 次；临时计数 `GlobalAlloc`）

| 调用 | 旧基线 | 新实现 | 分配次数（旧 → 新，每次） |
| --- | ---: | ---: | --- |
| `normalize_encoding("utf-8")` | —（Phase 1 未单测 canonical） | 3.047ms | 2 → 0（旧按 `UTF-8` 别名测得） |
| `normalize_encoding("UTF-8")` | 38.44ms | 48.887ms | 2 → 0（13 bytes → 0） |
| `normalize_encoding("gbk")` | 36.14ms | 3.694ms | 2 → 0 |
| `normalize_encoding("UTF-16 LE")` | 45.27ms | 55.907ms | 2 → 0 |
| `trim_line_cr("utf-8")` | 39.77ms | 2.680ms | 2 → 0 |
| `trim_line_cr("UTF-8")` | — | 55.278ms | 2 → 0 |
| `trim_line_cr("UTF-16 LE")` | — | 66.378ms | 2 → 0 |
| `decode_cow("utf-8")` ×100,000 | —（3.0ms 量级，2 次分配/调用） | 1.224ms | 2 → 0（有效 `Cow::Borrowed`） |
| `decode_cow("gbk")` ×100,000 | —（3 次分配/调用） | 3.414ms | 3 → 1（仅解码结果 `String`） |
| `decode_cow("utf-16-le")` ×100,000 | —（3 次分配/调用） | 5.259ms | 3 → 1（仅解码结果 `String`） |

说明：别名路径（如 `"UTF-8"`）需走 ASCII 规范化 + 二分查找，单调用原始耗时约 49ns（旧实现含 2 次堆分配约 38ns）；canonical id 路径 3ns、零分配，逐行解码路径始终传 canonical id 故收益显著（1.3GB 遍历 3.50×，小 fixture 2–3.5×）。`SourceFile` 逐行 UTF-8 分配从 4 次/行降至 0 次/行；GBK/UTF-16 从 5 次/行降至 1 次/行。

### 分配计数回归测试

独立 integration test binary `crates/loglayer-core/tests/encoding_allocations.rs`（单测试、单线程顺序、计数 `GlobalAlloc`，不依赖 timing、不污染 lib 并行单测）覆盖：全部 11 canonical id 与全部 ASCII 别名（大小写/分隔符/空白变体）的 `normalize_encoding`/`trim_line_cr`/有效 UTF-8 `decode_cow` 分配 = 0；GBK/UTF-16 LE/BE `decode_cow` 恰好 1 次分配/调用；`SourceFile::decode_cow` 2,000 行 UTF-8 CRLF 零分配且全部 `Cow::Borrowed`；非 ASCII 回退与非法 UTF-8 替换语义正确。`cargo test -p loglayer-core --test encoding_allocations` 通过。
## 逐行渲染/变换预编译性能优化（2026-12-31）

环境：WSL2 Linux（`6.6.87.2-microsoft-standard-WSL2`），CPU Intel Core i5-13400（16 逻辑线程/8 核），内存 11GiB，`rustc 1.101.0`，release 构建；`/tmp/opencode/large_test.log` 1,311,409,579 字节 / 22,919,353 行；真实 730 行窗口取自物理行 1,000,000..1,000,729（平均 54.5 字节/行）；JSONL fixture 730 行合成对象（平均 156.7 字节/行）。临时基准与基线副本（`/tmp/opencode/render_bench2*`、`/tmp/opencode/baseline_repo`、`/tmp/opencode/loglayer_old`、fixture/脚本）已清理，不入库。

- 核心基准（同轮旧/新，release）：`cargo build --release --offline` 后运行 `render_bench2_old`（旧 `render_line_content`/`transform_content` 逐行实现）与 `render_bench2_new`（新 `RenderPlan`/`TransformPlan` 每窗口预编译一次）；旧/新均 5 轮，记录中位数与每轮原始值 (ms)。
- 宿主基准（同轮旧/新，release）：分别启动旧基线二进制 `/tmp/opencode/loglayer_old` 与新二进制 `target/release/loglayer`，临时 Node 全局 WebSocket 驱动 `open_file`、`apply_view`、`set_decorations` 与 `read_display_rows`；`read_display_rows` 5 轮、`CommitPlan`/`SetDecorations` 3 轮，记录中位数与原始值 (ms)。

### 核心渲染与变换（730 行窗口，同轮旧/新）

| 场景 | 旧中位数 (ms) | 旧原始值 (ms) | 新中位数 (ms) | 新原始值 (ms) | 加速 |
|:-----|-----:|:-----|-----:|:-----|-----:|
| RENDER HIGHLIGHT literal | 25.6886 | [25.312, 25.689, 26.069, 24.68, 26.753] | 0.0966 | [0.097, 0.158, 0.125, 0.087, 0.081] | 265.93× |
| RENDER HIGHLIGHT regex | 45.3874 | [45.437, 44.974, 45.32, 45.387, 45.79] | 0.1291 | [0.135, 0.134, 0.129, 0.128, 0.128] | 351.57× |
| RENDER HIGHLIGHT wholeWord | 25.5319 | [25.532, 25.906, 24.82, 24.676, 26.526] | 0.0750 | [0.078, 0.076, 0.074, 0.075, 0.074] | 340.43× |
| RENDER HIGHLIGHT regex+wholeWord | 762.4678 | [762.468, 779.021, 775.935, 760.148, 755.717] | 1.0612 | [1.294, 1.041, 1.053, 1.061, 1.069] | 718.50× |
| RENDER ROWTINT | 25.0429 | [32.677, 25.043, 27.303, 24.608, 24.574] | 0.0640 | [0.079, 0.075, 0.064, 0.061, 0.06] | 391.30× |
| RENDER LEVEL default | 142.4939 | [142.172, 142.562, 144.434, 142.494, 141.709] | 0.3591 | [0.406, 0.355, 0.359, 0.361, 0.352] | 396.81× |
| RENDER LEVEL configured3 | 72.5937 | [71.633, 72.691, 70.986, 72.594, 75.588] | 0.1720 | [0.174, 0.19, 0.172, 0.172, 0.171] | 422.06× |
| RENDER JSON_STRUCTURED explicit | 140.7734 | [132.746, 153.566, 149.02, 140.773, 135.151] | 1.3470 | [1.343, 1.434, 1.411, 1.347, 1.34] | 104.51× |
| RENDER json_lines auto | 131.6322 | [128.761, 131.416, 131.632, 138.428, 138.727] | 1.3474 | [1.347, 1.309, 1.351, 1.388, 1.342] | 97.69× |
| RENDER JSON_FIELD equals | 0.5528 | [0.626, 0.688, 0.551, 0.539, 0.553] | 0.4426 | [0.443, 0.472, 0.452, 0.44, 0.439] | 1.25× |
| RENDER JSON_FIELD contains | 0.6019 | [0.678, 0.619, 0.596, 0.602, 0.589] | 0.5790 | [0.473, 0.58, 0.46, 0.687, 0.579] | 1.04× |
| RENDER JSON_FIELD regex | 27.8467 | [27.835, 27.952, 28.476, 26.495, 27.847] | 0.5291 | [0.519, 0.536, 0.529, 0.523, 0.538] | 52.63× |
| RENDER JSON_FIELD gt | 0.5952 | [0.591, 0.598, 0.595, 0.601, 0.593] | 0.4742 | [0.483, 0.474, 0.623, 0.466, 0.47] | 1.26× |
| RENDER JSON_STRUCTURED+JSON_FIELD | 372.8016 | [372.802, 381.622, 371.279, 374.388, 371.983] | 2.6037 | [2.604, 2.568, 2.791, 2.567, 2.609] | 143.18× |
| RENDER combined 5 layers | 373.0073 | [373.007, 373.137, 369.62, 376.947, 371.767] | 2.5901 | [2.638, 2.59, 2.592, 2.587, 2.548] | 144.01× |
| RENDER no layers plan | 0.0051 | [0.005, 0.005, 0.005, 0.005, 0.005] | 0.0051 | [0.005, 0.005, 0.005, 0.005, 0.005] | 1.00× |
| TRANSFORM TRANSFORM literal | 55.7446 | [55.501, 55.691, 57.138, 55.902, 55.745] | 0.1675 | [0.176, 0.168, 0.188, 0.165, 0.161] | 332.80× |
| TRANSFORM TRANSFORM regex captures | 79.7356 | [79.736, 82.162, 80.499, 76.629, 76.615] | 0.2317 | [0.248, 0.236, 0.232, 0.22, 0.232] | 344.13× |
| TRANSFORM TRANSFORM regex+wholeWord | 862.7730 | [863.403, 862.773, 865.085, 862.307, 862.066] | 1.3094 | [1.296, 1.308, 1.309, 1.357, 1.359] | 658.91× |
| TRANSFORM REPLACE literal | 60.1251 | [61.03, 61.08, 60.125, 59.776, 58.691] | 0.1761 | [0.19, 0.167, 0.223, 0.176, 0.163] | 341.43× |
| TRANSFORM TRANSFORM+REPLACE combo | 149.6861 | [150.131, 149.686, 148.437, 149.37, 149.694] | 0.3912 | [0.418, 0.433, 0.38, 0.368, 0.391] | 382.63× |
| TRANSFORM no transforms | 0.0296 | [0.03, 0.03, 0.03, 0.029, 0.029] | 0.0222 | [0.028, 0.022, 0.022, 0.022, 0.022] | 1.33× |
| FULL no layers | 0.0253 | [0.025, 0.025, 0.025, 0.025, 0.025] | 0.0258 | [0.026, 0.026, 0.026, 0.026, 0.026] | 0.98× |
| FULL TRANSFORM+HIGHLIGHT | 88.4981 | [87.613, 88.498, 86.741, 88.636, 89.05] | 0.2807 | [0.262, 0.384, 0.269, 0.281, 0.357] | 315.28× |
| FULL JSONL+HIGHLIGHT | 175.3646 | [171.082, 175.365, 171.488, 176.958, 175.667] | 1.5734 | [1.573, 1.533, 1.551, 1.597, 1.684] | 111.46× |

### 核心渲染与变换（100 行窗口，同轮旧/新）

| 场景 | 旧中位数 (ms) | 旧原始值 (ms) | 新中位数 (ms) | 新原始值 (ms) | 加速 |
|:-----|-----:|:-----|-----:|:-----|-----:|
| RENDER HIGHLIGHT literal | 3.3988 | [3.567, 4.264, 3.399, 3.28, 3.352] | 0.0451 | [0.052, 0.047, 0.045, 0.044, 0.044] | 75.36× |
| RENDER HIGHLIGHT regex | 5.9159 | [6.115, 5.57, 5.919, 5.916, 5.648] | 0.0741 | [0.081, 0.076, 0.074, 0.072, 0.072] | 79.84× |
| RENDER HIGHLIGHT wholeWord | 3.7002 | [3.944, 3.882, 3.351, 3.294, 3.7] | 0.0428 | [0.045, 0.044, 0.043, 0.042, 0.042] | 86.45× |
| RENDER HIGHLIGHT regex+wholeWord | 102.6079 | [102.333, 102.608, 102.786, 100.692, 102.681] | 1.1613 | [1.003, 1.526, 1.164, 1.161, 1.064] | 88.36× |
| RENDER ROWTINT | 3.4263 | [3.499, 3.288, 3.812, 3.346, 3.426] | 0.0558 | [0.056, 0.056, 0.052, 0.07, 0.047] | 61.40× |
| RENDER LEVEL default | 19.8068 | [19.776, 19.639, 20.528, 23.006, 19.807] | 0.2463 | [0.246, 0.237, 0.249, 0.255, 0.242] | 80.42× |
| RENDER LEVEL configured3 | 9.7944 | [10.235, 10.169, 9.276, 9.794, 9.577] | 0.1173 | [0.127, 0.12, 0.115, 0.117, 0.114] | 83.50× |
| RENDER JSON_STRUCTURED explicit | 17.5350 | [17.692, 17.523, 17.793, 17.509, 17.535] | 0.3619 | [0.362, 0.405, 0.371, 0.349, 0.335] | 48.45× |
| RENDER json_lines auto | 18.3376 | [19.297, 18.188, 18.338, 18.428, 17.969] | 0.3441 | [0.344, 0.359, 0.347, 0.342, 0.339] | 53.29× |
| RENDER JSON_FIELD equals | 0.0801 | [0.093, 0.08, 0.08, 0.082, 0.073] | 0.0608 | [0.061, 0.061, 0.061, 0.061, 0.06] | 1.32× |
| RENDER JSON_FIELD contains | 0.0930 | [0.085, 0.085, 0.093, 0.229, 0.094] | 0.0638 | [0.063, 0.064, 0.064, 0.074, 0.067] | 1.46× |
| RENDER JSON_FIELD regex | 3.6301 | [3.63, 3.565, 3.688, 3.864, 3.624] | 0.1059 | [0.126, 0.112, 0.105, 0.102, 0.106] | 34.28× |
| RENDER JSON_FIELD gt | 0.0824 | [0.082, 0.082, 0.087, 0.082, 0.083] | 0.0662 | [0.066, 0.067, 0.066, 0.067, 0.065] | 1.24× |
| RENDER JSON_STRUCTURED+JSON_FIELD | 51.0290 | [50.535, 50.005, 51.029, 52.377, 57.932] | 0.8821 | [0.828, 0.834, 1.003, 0.954, 0.882] | 57.85× |
| RENDER combined 5 layers | 50.5236 | [51.311, 50.512, 50.423, 51.063, 50.524] | 0.8745 | [0.854, 0.863, 0.875, 0.962, 0.93] | 57.77× |
| RENDER no layers plan | 0.0007 | [0.001, 0.001, 0.001, 0.001, 0.001] | 0.0007 | [0.001, 0.001, 0.001, 0.001, 0.001] | 1.00× |
| TRANSFORM TRANSFORM literal | 7.5960 | [7.596, 7.977, 7.515, 8.131, 7.399] | 0.0979 | [0.099, 0.096, 0.109, 0.098, 0.095] | 77.59× |
| TRANSFORM TRANSFORM regex captures | 10.1653 | [10.747, 9.956, 10.528, 9.959, 10.165] | 0.1289 | [0.133, 0.129, 0.126, 0.126, 0.129] | 78.86× |
| TRANSFORM TRANSFORM regex+wholeWord | 119.5242 | [119.524, 122.764, 117.188, 118.224, 124.676] | 1.1985 | [1.187, 1.234, 1.199, 1.181, 1.207] | 99.73× |
| TRANSFORM REPLACE literal | 8.8227 | [8.899, 8.823, 8.993, 8.143, 8.071] | 0.0977 | [0.106, 0.102, 0.098, 0.096, 0.096] | 90.30× |
| TRANSFORM TRANSFORM+REPLACE combo | 20.4817 | [20.482, 20.103, 20.884, 20.429, 20.753] | 0.2327 | [0.289, 0.237, 0.228, 0.233, 0.232] | 88.02× |
| TRANSFORM no transforms | 0.0041 | [0.004, 0.004, 0.004, 0.004, 0.004] | 0.0033 | [0.003, 0.003, 0.003, 0.003, 0.003] | 1.24× |
| FULL no layers | 0.0036 | [0.004, 0.004, 0.004, 0.004, 0.004] | 0.0038 | [0.004, 0.004, 0.004, 0.004, 0.004] | 0.95× |
| FULL TRANSFORM+HIGHLIGHT | 11.9113 | [11.74, 11.911, 11.426, 12.391, 12.104] | 0.1467 | [0.184, 0.152, 0.146, 0.142, 0.147] | 81.19× |
| FULL JSONL+HIGHLIGHT | 23.0010 | [23.377, 23.927, 23.001, 22.909, 22.966] | 0.4504 | [0.468, 0.45, 0.453, 0.422, 0.443] | 51.07× |

### 宿主 RPC `read_display_rows`（100/730 行，同轮旧/新；旧基线为同机改造前二进制）

| 场景 | 旧 100 行中位/原始 (ms) | 新 100 行中位/原始 (ms) | 100 加速 | 旧 730 行中位/原始 (ms) | 新 730 行中位/原始 (ms) | 730 加速 |
|:-----|:-----|:-----|-----:|:-----|:-----|-----:|
| no layers | 0.642 / [0.813,0.682,0.642,0.584,0.637] | 0.621 / [1.087,0.755,0.621,0.575,0.537] | 1.03× | 1.819 / [1.949,1.804,1.646,1.840,1.819] | 1.577 / [1.751,1.751,1.529,1.502,1.577] | 1.15× |
| HIGHLIGHT literal | 5.207 / [6.038,5.190,5.207,4.917,5.848] | 0.825 / [0.951,0.825,0.599,1.045,0.660] | 6.31× | 34.120 / [34.914,33.550,32.836,36.991,34.120] | 1.901 / [1.901,2.415,1.805,2.236,1.800] | 17.95× |
| HIGHLIGHT regex | 8.632 / [8.967,9.084,8.632,8.139,8.259] | 0.582 / [0.615,0.791,0.582,0.561,0.535] | 14.83× | 57.899 / [73.108,58.396,56.393,57.899,56.470] | 1.982 / [1.592,1.660,2.272,2.022,1.982] | 29.21× |
| HIGHLIGHT wholeWord | 5.518 / [5.835,5.518,5.034,4.750,5.550] | 0.606 / [0.762,0.557,0.606,0.846,0.542] | 9.11× | 32.846 / [32.702,33.463,32.680,32.846,33.103] | 1.764 / [1.720,1.838,1.764,1.741,1.827] | 18.62× |
| HIGHLIGHT regex+wholeWord | 117.635 / [120.267,119.314,115.670,117.635,113.095] | 0.602 / [0.683,0.615,0.589,0.602,0.522] | 195.41× | 787.223 / [841.311,789.821,787.223,765.428,780.418] | 1.813 / [1.585,1.584,1.822,2.090,1.813] | 434.21× |
| ROWTINT | 5.894 / [5.894,5.053,5.002,6.050,5.955] | 0.629 / [0.555,0.708,0.629,0.660,0.547] | 9.37× | 32.614 / [35.384,32.614,34.081,32.051,32.448] | 1.716 / [1.716,1.405,1.690,2.559,2.166] | 19.01× |
| LEVEL default | 29.012 / [29.012,29.842,29.154,28.623,28.307] | 0.845 / [1.460,0.845,0.850,0.753,0.711] | 34.33× | 208.808 / [208.808,210.090,208.087,210.732,207.055] | 2.589 / [2.771,2.507,2.492,2.589,3.591] | 80.65× |
| LEVEL configured3 | 19.020 / [20.368,18.811,19.273,19.020,18.501] | 0.920 / [3.593,0.920,0.980,0.773,0.838] | 20.67× | 132.711 / [134.176,132.517,132.667,132.711,133.938] | 2.914 / [3.082,3.079,2.914,2.715,2.775] | 45.54× |
| TRANSFORM literal | 9.953 / [9.953,9.907,9.872,9.984,10.179] | 0.536 / [0.607,0.693,0.450,0.527,0.536] | 18.57× | 61.616 / [61.636,61.559,63.605,60.762,61.616] | 1.497 / [1.436,1.378,1.558,1.497,1.561] | 41.16× |
| TRANSFORM regex captures | 11.808 / [12.639,11.838,11.569,11.808,11.685] | 0.545 / [0.576,0.567,0.498,0.545,0.531] | 21.67× | 79.160 / [78.703,79.160,78.252,79.329,80.809] | 1.457 / [1.457,1.371,1.454,1.548,1.514] | 54.33× |
| TRANSFORM regex+wholeWord | 121.050 / [124.134,120.770,121.050,118.763,121.404] | 0.551 / [0.611,0.610,0.551,0.540,0.475] | 219.69× | 883.620 / [873.192,884.898,883.620,891.519,881.677] | 1.471 / [1.501,1.471,1.484,1.452,1.416] | 600.69× |
| REPLACE literal | 9.487 / [9.487,9.713,9.266,9.649,9.461] | 0.479 / [0.475,0.479,0.384,0.547,0.540] | 19.81× | 64.918 / [64.918,65.391,64.817,65.067,63.738] | 1.408 / [1.408,1.372,1.529,1.389,1.471] | 46.11× |
| TRANSFORM+REPLACE combo | 22.250 / [22.250,21.579,22.377,22.029,22.685] | 0.520 / [0.565,0.496,0.520,0.400,0.526] | 42.79× | 153.478 / [153.907,149.951,153.478,153.104,153.662] | 1.551 / [1.546,1.675,1.586,1.445,1.551] | 98.95× |
| JSONL auto | 22.415 / [25.873,22.439,22.415,21.589,21.814] | 1.769 / [1.824,1.769,1.679,1.674,1.926] | 12.67× | 159.401 / [157.060,159.401,158.059,161.269,162.561] | 10.726 / [10.726,11.227,10.362,11.232,10.198] | 14.86× |
| JSONL+HIGHLIGHT | 28.766 / [28.766,28.056,29.030,29.061,28.559] | 1.903 / [1.903,1.827,1.782,2.287,2.202] | 15.12× | 186.882 / [186.508,188.235,186.882,188.283,185.008] | 11.346 / [11.346,14.952,10.035,10.432,12.141] | 16.47× |
| JSON_STRUCTURED explicit | 39.764 / [39.764,40.086,38.618,38.628,39.976] | 3.036 / [4.326,3.036,2.851,3.001,3.862] | 13.10× | 281.807 / [277.152,286.587,275.855,287.004,281.807] | 17.979 / [18.691,16.906,17.833,17.979,18.475] | 15.67× |
| JSON_FIELD equals | 20.565 / [22.291,20.565,20.255,20.147,20.741] | 2.236 / [2.236,2.374,2.416,1.893,2.202] | 9.20× | 144.026 / [142.000,144.210,144.611,144.026,142.611] | 11.422 / [16.254,11.520,11.422,10.389,10.471] | 12.61× |
| JSON_FIELD contains | 20.249 / [20.408,20.451,20.179,20.151,20.249] | 2.035 / [1.866,2.042,2.035,1.858,2.573] | 9.95× | 144.190 / [144.190,143.132,146.573,144.859,143.242] | 10.935 / [16.817,11.361,10.329,10.710,10.935] | 13.19× |
| JSON_FIELD regex | 25.720 / [25.449,28.278,26.173,25.664,25.720] | 1.806 / [1.931,2.881,1.783,1.806,1.748] | 14.24× | 179.153 / [180.838,179.153,185.541,179.042,177.257] | 10.959 / [15.892,10.959,10.886,10.588,11.642] | 16.35× |
| JSON_FIELD gt | 20.484 / [20.635,20.484,20.347,20.530,20.339] | 1.761 / [1.835,1.761,1.658,1.906,1.679] | 11.63× | 146.405 / [144.973,146.493,144.489,148.320,146.405] | 11.625 / [15.649,11.071,11.625,11.035,14.995] | 12.59× |
| JSON_STRUCTURED+JSON_FIELD | 40.673 / [40.887,40.849,40.241,39.355,40.673] | 3.051 / [3.339,3.036,2.872,3.171,3.051] | 13.33× | 283.823 / [283.823,288.651,290.633,282.374,282.418] | 19.025 / [19.972,19.025,18.489,17.750,19.129] | 14.92× |
| combined 5 layers | 76.210 / [76.851,76.558,76.210,74.309,74.489] | 2.937 / [3.374,3.216,2.854,2.937,2.890] | 25.95× | 554.735 / [554.735,562.525,554.012,550.333,559.073] | 20.019 / [20.726,20.019,19.732,19.773,21.780] | 27.71× |

### 宿主提交/打开 ack 与计划构建开销（同轮旧/新）

| 指标 | 旧中位数 / 原始 (ms) | 新中位数 / 原始 (ms) | 变化 |
|:-----|:-----|:-----|:-----|
| open_file `real` | 296.090 / [318.026,296.090,293.814] | 290.215 / [305.865,290.215,287.247] | -5.875ms |
| open_file `jsonl` | 2.698 / [2.698] | 3.264 / [3.264] | +0.566ms |
| CommitPlan `no layers` | 0.480 / [0.636,0.480,0.432] | 0.553 / [0.810,0.550,0.553] | +0.073ms |
| CommitPlan `HIGHLIGHT literal` | 1.073 / [1.338,1.073,0.400] | 0.763 / [2.159,0.763,0.586] | -0.310ms |
| CommitPlan `HIGHLIGHT regex+wholeWord` | 0.441 / [0.453,0.441,0.432] | 2.051 / [2.118,1.765,2.051] | +1.610ms |
| CommitPlan `LEVEL default` | 0.695 / [2566.287,0.688,0.695] | 0.978 / [1859.573,0.978,0.926] | +0.283ms |
| CommitPlan `TRANSFORM literal` | 0.414 / [0.796,0.414,0.406] | 0.549 / [0.774,0.513,0.549] | +0.135ms |
| CommitPlan `JSONL auto` | 0.788 / [0.788,0.477,1.178] | 0.594 / [0.770,0.594,0.570] | -0.194ms |
| CommitPlan `combined 5 layers` | 0.451 / [0.961,0.451,0.416] | 1.404 / [202.452,1.404,1.299] | +0.953ms |
| SetDecorations `HIGHLIGHT literal` | 0.425 / [0.532,0.425,0.421] | 0.541 / [0.629,0.541,0.414] | +0.116ms |
| SetDecorations `HIGHLIGHT regex+wholeWord` | 0.594 / [0.589,0.772,0.594] | 0.429 / [0.588,0.429,0.425] | -0.165ms |
| SetDecorations `combined 5 layers` | 0.585 / [0.713,0.585,0.358] | 0.752 / [1.118,0.752,0.666] | +0.167ms |

说明：`CommitPlan`/`SetDecorations` 的 3 轮原始值中首轮可能包含冷 `compute_plan`（旧/新各有一次冷值），中位数取 2 轮热提交；`HIGHLIGHT regex+wholeWord` 单次计划构建约 0.99ms（RenderPlan）/1.13ms（TransformPlan），`combined 5 layers` 约 0.42ms + 0.18ms，属于视图提交一次性成本，相对逐行旧实现 730 行数百 ms 远低；其余典型配置单次计划构建（新实现，1,000 次中位数）：

| 计划构建 | 配置 | 单次中位数 (µs) |
|:-----|:-----|-----:|
| RenderPlan | HL literal | 30.337 |
| RenderPlan | HL regex+wholeWord | 976.167 |
| RenderPlan | LEVEL default | 197.247 |
| RenderPlan | JSON_STRUCTURED | 105.070 |
| RenderPlan | JSON_FIELD regex | 29.934 |
| RenderPlan | combined | 419.879 |
| TransformPlan | TRANSFORM literal | 68.202 |
| TransformPlan | TRANSFORM regex | 95.338 |
| TransformPlan | TRANSFORM regex+wholeWord | 1127.994 |
| TransformPlan | TRANSFORM+REPLACE | 182.762 |

### 无图层/空配置/禁用/单行回归（核心，同轮旧/新）

| 场景 | 旧中位数 (ms) | 新中位数 (ms) | 变化 |
|:-----|-----:|-----:|-----:|
| RENDER 730 no layers plan | 0.005100 | 0.005100 | +0.00% |
| RENDER 100 no layers plan | 0.000700 | 0.000700 | +0.00% |
| TRANSFORM 730 no transforms | 0.029600 | 0.022200 | -25.00% |
| TRANSFORM 100 no transforms | 0.004100 | 0.003300 | -19.51% |
| FULL 730 no layers | 0.025300 | 0.025800 | +1.98% |
| FULL 100 no layers | 0.003600 | 0.003800 | +5.56% |
| DIRECT single no layers | 0.000023 | 0.000017 | -26.09% |
| DIRECT single disabled layer | 0.000023 | 0.000017 | -26.09% |

宿主无图层 `read_display_rows` 100/730 行：旧 0.642/1.819ms → 新 0.621/1.577ms（不回退）；核心无图层 730 行 0.0253→0.0258ms（+1.98%，噪声内）；禁用层/单行直接 API 17ns vs 旧 23ns（不回退）。`open_file` 真实大日志 296.090→290.215ms、730 行 JSONL 2.698→3.264ms（均在噪声/≤2ms 内）。

### 计划复用/内存证据（确定性）

- `crates/loglayer-core` 单测：`render_plan_matches_legacy_reference_across_types_combinations_and_edges` 覆盖全部渲染层类型/组合/禁用/非法配置/JSON/组合边界对拍旧逐行参考实现；`transform_plan_matches_legacy_per_call_compilation` 覆盖 TRANSFORM/REPLACE 模板、捕获组、整词、回退与多层链式对拍旧逐行编译；`render_visible_rows_compiles_plans_once_per_window` 通过 test-only 线程局部编译计数断言 3 行窗口仅编译 1 次 `RenderPlan` + 1 次 `TransformPlan`，`render_line_content` 兼容入口保持旧签名；`render_plan_skips_disabled_layers_and_empty_plan_is_noop` 断言禁用/无图层空计划不产生段/样式。
- `crates/loglayer-local` 单测：`display_rows_reuse_plans_and_refresh_on_layer_and_json_info_changes` 通过 `Arc::ptr_eq` 断言重复读取复用同一计划、仅颜色变化/变换层变化/`json_info` 变化会替换计划并更新 token/content；`display_rows_merges_small_hidden_gaps_without_changing_visible_rows` 断言过滤视图合并 ≤4 行隐藏间隙后输出逐字段不变；`export_snapshot_holds_own_transform_plan_across_session_layer_update` 断言 `ExportSnapshot` 持有自身计划并在会话后续图层修改后输出不变；`watch_refresh_rebuilds_render_plan_when_json_lines_detection_changes` 断言 watch 刷新重建自动 JSON 计划；`apply_view_and_decorations_refresh_precompiled_render_and_transform_plans` 断言 RPC `ApplyView`/`SetDecorations` 热路径刷新计划。
- 计划仅按视图持有 O(layers) 个编译 regex/预计算 token/JSON 字段配置，无逐行缓存、无全局/线程局部动态缓存（只有测试用编译计数钩子为 `#[cfg(test)]`）；`ExportSnapshot` 克隆自身 `Arc<TransformPlan>` 并在导出结束释放；旧计划随 Session/快照释放。
- 说明：`docs/BENCHMARKS.md` 仅在本节最小追加，未改动既有各轮记录；临时基准/基线副本/fixture/脚本已清理。


## 稀疏/过滤物理行批量读取优化（2026-12-31）

环境：WSL2 Linux（`6.6.87.2-microsoft-standard-WSL2`），Intel Core i5-13400（16 逻辑线程/8 核），内存 11GiB，`rustc 1.101.0`/`cargo 1.101.0`，release 构建。真实日志 `/tmp/opencode/large_test.log`：1,311,409,579 字节 / 22,919,353 行 / 1251 个 1MiB 稀疏检查点。同轮旧/新对比：
- 核心旧路径 = 当前二进制内保留的逐行 `SourceFile::read_physical`（及同逻辑逐行渲染参考），新路径 = `SourceFile::read_physical_lines` 与接入后的 `render_visible_rows`；临时 Cargo 基准 `/tmp/opencode/line_bench3`（path 依赖 `loglayer-core`，`cargo build --release --offline`），每场景预热 1 次后 7 轮取中位数并记录原始值。
- 宿主旧/新 = 改造前 release 二进制副本 `/tmp/opencode/loglayer_old` 与新 `target/release/loglayer`，分别以 `--no-browser --port 12448/12449 --allowed-root /tmp/opencode` 启动，临时 Node 全局 WebSocket 脚本 `host_bench3.mjs` 驱动；同一脚本/同一 fixture/同一轮顺序执行，每场景预热 1 次后 5 轮（导出 7 轮）取中位数并记录原始值（RPC 耗时含 WebSocket 往返与 JSON 序列化）。
- 导出同块原 fixture：1.1MB/17,000 行，第 16,000 + 6i（i=0..149）行为 `[ERROR]`（过滤后 150 行位于同一 1MiB 块深处）；隔离 fixture：18KB/17,000 行（16,000 行空行 + 同位置 150 条 `ERROR` 行），避免宿主导出快照约 5ms 文件指纹固定开销主导。
- 临时基准程序、基线二进制、Node 脚本、fixture 与日志均在 `/tmp/opencode`，完成后清理不入库；未改协议/前端/依赖/版本。

### 核心物理行批量读取（真实 1.3GB，同轮旧/新，7 轮中位数）

| 场景 | 旧中位数 (ms) | 旧原始值 (ms) | 新中位数 (ms) | 新原始值 (ms) | 加速 |
|:-----|-----:|:-----|-----:|:-----|-----:|
| 同块间隔 6 ×150 @1,000,000 | 15.3033 | [14.057, 14.481, 14.578, 15.303, 15.316, 15.309, 15.323] | 0.1183 | [0.119, 0.118, 0.12, 0.119, 0.117, 0.118, 0.118] | 129.35× |
| 同块间隔 6 ×150 @5,000,000 | 10.2453 | [10.206, 10.306, 10.182, 10.289, 10.245, 10.262, 10.232] | 0.1268 | [0.127, 0.128, 0.127, 0.126, 0.125, 0.141, 0.126] | 80.79× |
| 同块间隔 200 ×50 @1,000,000 | 2.7072 | [2.677, 2.71, 2.707, 2.677, 2.727, 2.674, 2.837] | 0.1737 | [0.175, 0.174, 0.183, 0.175, 0.173, 0.173, 0.173] | 15.58× |
| 跨检查点间隔 6 ×150 | 1.4430 | [1.565, 1.47, 1.436, 1.435, 1.459, 1.441, 1.443] | 0.1287 | [0.129, 0.128, 0.128, 0.128, 0.142, 0.131, 0.129] | 11.21× |
| 宽间隔 7000 ×150（跨度 1,043,000 行 ≈53 块） | 8.4108 | [8.411, 8.23, 8.578, 8.267, 8.876, 8.268, 8.954] | 5.8972 | [6.294, 5.897, 5.794, 5.96, 5.853, 5.843, 5.948] | 1.43× |
| 大间隙 2 行（1,000,000 与 11,000,000） | 0.1072 | [0.111, 0.107, 0.107, 0.107, 0.108, 0.107, 0.108] | 0.1076 | [0.108, 0.107, 0.107, 0.117, 0.109, 0.107, 0.108] | 1.00×（不回退） |
| 连续 730 行 @1,000,000 | 70.0667 | [68.643, 67.885, 70.067, 70.721, 69.649, 74.494, 74.906] | 0.1717 | [0.181, 0.182, 0.171, 0.17, 0.17, 0.195, 0.172] | 408.18× |
| 单行 @1,000,000 | 0.0968 | [0.097, 0.097, 0.097, 0.097, 0.097, 0.109, 0.097] | 0.0977 | [0.097, 0.097, 0.098, 0.099, 0.098, 0.098, 0.098] | 0.99×（不回退） |
| 重复 100 次同一行 @1,000,000 | 9.8279 | [10.142, 10.101, 9.828, 9.929, 9.048, 9.135, 9.216] | 0.0945 | [0.098, 0.095, 0.095, 0.095, 0.094, 0.094, 0.094] | 103.99× |
| 乱序间隔 6 ×150 @1,000,000 | 14.1688 | [15.41, 14.422, 14.159, 14.169, 14.035, 13.901, 14.21] | 0.1142 | [0.12, 0.114, 0.113, 0.123, 0.114, 0.113, 0.115] | 124.09× |
| 降序间隔 6 ×150 @1,000,000 | 13.9543 | [13.931, 13.954, 14.037, 13.972, 14.0, 13.911, 13.948] | 0.1098 | [0.11, 0.11, 0.109, 0.11, 0.11, 0.303, 0.139] | 127.13× |
| `render_visible_rows` 无过滤 100 @1,000,000 | 9.5699 | [9.91, 10.035, 9.733, 9.155, 9.287, 9.202, 9.57] | 0.1034 | [0.104, 0.103, 0.111, 0.104, 0.102, 0.103, 0.103] | 92.54× |
| `render_visible_rows` 过滤 ERROR 100 @visible 500,000 | 9.4380 | [9.438, 9.374, 9.664, 9.358, 9.704, 9.377, 9.491] | 0.1159 | [0.116, 0.116, 0.125, 0.118, 0.115, 0.115, 0.115] | 81.42× |
| `render_visible_rows` 过滤 ERROR 730 @visible 500,000 | 37.3249 | [39.725, 40.232, 38.139, 36.724, 36.73, 36.965, 37.325] | 0.2598 | [0.263, 0.258, 0.257, 0.296, 0.258, 0.271, 0.26] | 143.69× |

说明：宽间隔 7000 ×150 跨度 1,043,000 行覆盖约 53 个检查点块，每块 2–3 个目标；块内相邻目标相距 7000 行仍需顺序扫描，故为 1.43× 不回退而非 10×；大间隙/单行与逐行 locate 同量级（0.107/0.098ms）不退化；同块/连续/重复/乱序/降序与渲染窗口均 ≥10×（多数 80–408×）。

### 宿主 RPC（真实 1.3GB + 导出 fixture，同轮旧/新，5/7 轮中位数）

| 场景 | 旧中位数 (ms) | 旧原始值 (ms) | 新中位数 (ms) | 新原始值 (ms) | 加速/结论 |
|:-----|-----:|:-----|-----:|:-----|:-----|
| `open_file` | 289.192 | 单次 | 298.230 | 单次 | 噪声/不涉及批量读取 |
| `read_display_rows` 无过滤 100 @1,000,000 | 0.588 | [0.723, 0.596, 0.535, 0.566, 0.588] | 0.603 | [0.615, 0.603, 0.636, 0.551, 0.592] | +2.6% 噪声内（不回退） |
| `read_visible_lines` 无过滤 100 @1,000,000 | 0.635 | [0.712, 0.635, 0.869, 0.580, 0.545] | 0.622 | [0.622, 0.655, 0.527, 0.623, 0.574] | 更快/不回退 |
| `get_lines_by_indices` 连续 100 @1,000,000 | 9.612 | [9.421, 9.568, 9.815, 9.672, 9.612] | 0.516 | [0.548, 0.462, 0.671, 0.516, 0.428] | 18.63× |
| `get_lines_by_indices` 间隔 6 ×100 @1,000,000 | 9.811 | [9.811, 9.755, 9.672, 9.916, 10.058] | 0.510 | [0.529, 0.520, 0.458, 0.510, 0.445] | 19.24× |
| `get_lines_by_indices` 乱序 100 @1,000,000 | 9.789 | [9.957, 9.741, 9.789, 10.035, 9.651] | 0.464 | [0.481, 0.464, 0.466, 0.449, 0.428] | 21.10× |
| `get_lines_by_indices` 宽间隔 400k ×50 | 2.730 | [3.252, 2.833, 2.697, 2.730, 2.706] | 2.784 | [2.794, 2.966, 2.772, 2.784, 2.680] | +2.0% 噪声内（跨块不回退） |
| `apply_view` FILTER ERROR（一次性计划扫描） | 916.403 | 单次 | 856.742 | 单次 | 不在本轮范围 |
| `read_display_rows` 过滤 ERROR 100 @visible 500,000 | 11.534 | [11.534, 13.064, 11.496, 11.324, 11.839] | 0.877 | [0.986, 0.794, 0.877, 1.066, 0.801] | 13.15× |
| `read_display_rows` 过滤 ERROR 730 @visible 500,000 | 44.974 | [46.479, 43.190, 43.769, 44.974, 47.302] | 2.936 | [2.699, 3.189, 2.936, 3.384, 2.665] | 15.32× |
| `read_visible_lines` 过滤 ERROR 100 @visible 500,000 | 11.410 | [11.422, 11.417, 11.410, 11.153, 11.020] | 0.657 | [0.657, 0.709, 0.620, 0.731, 0.630] | 17.37× |
| `get_search_results_page` ERROR 100 @rank 500,000 | 11.188 | [11.089, 11.886, 11.217, 11.188, 10.913] | 0.765 | [0.938, 0.745, 0.816, 0.764, 0.765] | 14.63× |
| `get_search_results_page` ERROR 200 @rank 500,000 | 22.226 | [22.108, 21.986, 23.054, 22.226, 22.592] | 0.992 | [1.034, 0.992, 0.913, 0.786, 1.067] | 22.41× |
| `get_search_results_page` ERROR 730 @rank 500,000（上限 200 行） | 22.416 | [22.044, 22.860, 23.260, 22.416, 22.122] | 0.850 | [1.058, 1.015, 0.850, 0.779, 0.729] | 26.37× |
| `get_search_results_page` ERROR 200 @rank 1,000,000（近检查点） | 1.848 | [1.814, 1.892, 1.848, 1.761, 2.042] | 0.704 | [0.841, 1.072, 0.704, 0.681, 0.611] | 2.63×（不回退） |
| `get_search_results_page` ERROR 200 @rank 2,000,000 | 5.514 | [5.718, 5.672, 5.472, 5.514, 5.442] | 0.698 | [0.656, 0.586, 0.836, 0.824, 0.698] | 7.90×；读定位 ≥10×，RPC 固定下界见下 |
| `export_visible_content` 过滤跨块 rare 42 行（真实 1.3GB） | 5.846 | [7.109, 6.186, 5.707, 5.749, 5.846, 5.883, 5.744] | 6.131 | [6.131, 6.099, 5.896, 5.785, 6.401, 6.790, 6.776] | +4.9% 噪声内（跨块每行仍需一次块内 locate，不回退） |
| `export_visible_content` 过滤同块 150 行（原 1.1MB fixture） | 16.442 | [17.015, 16.705, 16.936, 16.442, 15.677, 15.822, 15.598] | 5.826 | [5.876, 5.823, 5.826, 6.085, 5.669, 5.856, 5.666] | 2.82×（~5ms 文件指纹固定开销主导） |
| `export_visible_content` 过滤同块 150 行（18KB 隔离 fixture，独立 7 轮探针） | 13.342 | [13.193, 13.285, 13.328, 13.342, 13.593, 13.785, 14.702] | 0.657 | [0.608, 0.628, 0.657, 0.657, 0.673, 0.680, 0.793] | 20.30× |
| `apply_view` SEARCH ERROR highlight（一次性扫描） | 92.984 | 单次 | 97.280 | 单次 | 不在本轮范围 |

RPC 固定开销探针（新二进制，20 次中位数）：`ping` 0.363ms、`get_search_results_page count=0` 0.389ms、`read_display_rows count=0` 0.407ms；200 行搜索结果响应在 2M rank 的额外序列化/传输约 0.3ms，因此该场景 RPC 绝对耗时不可能达到 ≤0.56ms；读定位本身已从 ~5.1ms 降至 ~0.1ms（≥10×），RPC 整体 5.514→0.698ms（7.90×）已接近固定下界。导出原 1.1MB fixture 的 `export_visible_content` 同时包含快照捕获与前后校验的文件采样指纹（约 5ms，三次指纹），该固定开销不可由本轮行读取改动消除；18KB 隔离 fixture 证明行窗口读取本身 ≥20×。

### 验证与测试
- ATDD 红灯：实现前新增核心测试调用尚不存在的 `read_physical_lines` / `cursor_probe`，`cargo test -p loglayer-core read_physical_lines --no-run` 编译失败（24 errors, E0599/E0433）确认红；实现后全绿。
- `cargo test --workspace`：新增/改动测试全部通过（含新增核心对拍/多编码/边界/跨块/游标计数探针，宿主 `read_visible_lines`/`read_lines_by_indices`/`search_results_page` 对拍、`read_display_rows` 大间隙/占位/展开对拍、`ExportSnapshot` 过滤跨块对拍、watch append/rewrite 刷新与计划复用测试）；首次并行全量运行全绿，后续两次默认并行全量运行命中既有同大小原地改写时间戳抖动 `host::tests::coordinate_and_display_commands_reject_stale_source_before_watch_refresh`（17 字节同大小改写时 `source_baseline_state` 读到相同 size/mtime/ctime 而返回 Current；非本轮读取路径引入，第 6 轮已记录同款抖动），该测试单独连续 5/5 通过且 `cargo test --workspace -- --test-threads=1` 全绿（core 194 + integration 1/6/1、local 176、protocol 11 等）。`cargo check --workspace`、`npm run protocol:check` 全绿。
- 未写脆弱绝对耗时单测；未改协议/前端/依赖/字段/版本；未触碰 `access.rs`/`rpc.rs`/其它既定改动；未 commit/archive/升版本。

## 前端 LogViewer 预取缺口与引用稳定优化（2027-01-01）

环境：WSL2 Linux（`6.6.87.2-microsoft-standard-WSL2`），16 逻辑 CPU，内存 11GiB，Node `v24.24.0`，Vitest `4.1.12`，jsdom，mock 视口 `clientHeight=600`/`lineHeight=20`（`visibleRows=30`、`windowBuffer=50`、`windowSize=130`、稳态预取 730 行），`totalLines=10000`，`layoutRevision=7`。命令：`npx vitest run frontend/src/components/__tmp_perf_compare.test.tsx --maxWorkers=1 --reporter=verbose`（临时对比基线组件取自 `git show HEAD:frontend/src/components/LogViewer.tsx` 与改造后组件；同轮同 harness 统计 mock `readDisplayRows` 请求 `(start,count)`、包装 `applyLineWindow`/`applyGapLineWindow` 的对象替换数、mock `LogRow` 的 `React.memo` 渲染计数）。临时文件与输出已清理不入库；未改协议/后端/依赖/版本。

原始 stdout 摘录：

```json
PERF_BASELINE {"initialRequests":[{"start":0,"count":401},{"start":0,"count":430}],"initialTotalRows":831,"jumpRequest":{"start":150,"count":730},"move50":{"request":{"start":200,"count":730},"applyStat":{"kind":"applyLineWindow","start":200,"lineCount":730,"prevSize":880,"nextSize":930,"replacedExisting":680,"newKeys":50},"rendered":130,"visibleCount":130},"move25":{"request":{"start":225,"count":730},"applyStat":{"kind":"applyLineWindow","start":225,"lineCount":730,"prevSize":930,"nextSize":955,"replacedExisting":705,"newKeys":25},"rendered":130,"visibleCount":130},"coveredRequestCount":1,"continuousRequestCount":10,"continuousTotalRows":7300,"continuousFirstFew":[{"start":200,"count":730},{"start":250,"count":730},{"start":300,"count":730}]}
PERF_OPTIMIZED {"initialRequests":[{"start":0,"count":401},{"start":401,"count":29}],"initialTotalRows":430,"jumpRequest":{"start":430,"count":450},"move50":{"request":{"start":880,"count":50},"applyStat":{"kind":"applyGapLineWindow","start":880,"end":930,"lineCount":50,"prevSize":880,"nextSize":930,"written":50,"replacedExisting":0,"newKeys":50,"evicted":0},"rendered":0,"visibleCount":130},"move25":{"request":{"start":930,"count":25},"applyStat":{"kind":"applyGapLineWindow","start":930,"end":955,"lineCount":25,"prevSize":930,"nextSize":955,"written":25,"replacedExisting":0,"newKeys":25,"evicted":0},"rendered":0,"visibleCount":130},"coveredRequestCount":0,"continuousRequestCount":10,"continuousTotalRows":500,"continuousFirstFew":[{"start":880,"count":50},{"start":930,"count":50},{"start":980,"count":50}]}
```

| 场景 | 基线（旧） | 优化后（新） | 变化 |
|:-----|:-----|:-----|:-----|
| 稳态窗口平移 50 行请求 | `[200,930)` 730 行 | `[880,930)` 50 行 | 请求行数 -93.15% |
| 50 行平移已有 `DisplayRow` 被替换 | 680 对象 | 0 对象 | 消除 680/680 |
| 50 行平移可见 `LogRow` 重渲染 | 130 行 | 0 行 | 消除全部可见重渲染 |
| 稳态窗口平移 25 行请求 | `[225,955)` 730 行 | `[930,955)` 25 行 | 请求行数 -96.58% |
| 25 行平移已有 `DisplayRow` 被替换 | 705 对象 | 0 对象 | 消除 705/705 |
| 25 行平移可见 `LogRow` 重渲染 | 130 行 | 0 行 | 消除全部可见重渲染 |
| 完全覆盖窗口回滚请求次数 | 1 | 0 | 不再发 RPC |
| 首屏请求序列/总行数（初始 401）+视口测量 | `[0,401)`+`[0,430)` = 831 行 | `[0,401)`+`[401,430)` = 430 行 | 总请求行数 -48.25%，消除重复前缀 401 行 |
| 稳态跳转中部请求 | `[150,880)` 730 行 | `[430,880)` 450 行 | 只补未覆盖缺口 |
| 连续 10 次 50 行平移累计请求 | 10 次 / 7300 行 | 10 次 / 500 行 | 累计请求行数 -93.15% |

## SHA-256 硬件加速基线与候选调研（2027-01-01，Phase 1）

环境：WSL2 Linux `6.6.87.2-microsoft-standard-WSL2` x86_64，16 逻辑 CPU，11GiB RAM；`rustc 1.101.0`，`cargo 1.101.0`；CPU flags 含 `sha_ni`/`avx2`。fixture：`/tmp/opencode/large_test.log`（1,311,409,579 字节 / 22,919,353 行，SHA-256 `f893cda0205160ec510cef0494d4c47198a75e8a0e4ea3f66e3a837f531126c0`）与 30 个约 115KB gzip；临时项目 `/tmp/opencode/sha256_eval`（路径依赖 `crates/loglayer-core`，release，未改仓库代码，Phase 1 结束清理）。命令：`./target/release/sha256_eval big|chunks|small|inspect|fingerprint|convert`；预热 1 次后 3/5/10 轮中位数（原始值见 `openspec/changes/optimize-sha256-acceleration/design.md`），页缓存热。当前 `sha256.rs` 为自研标量实现；候选为 RustCrypto `sha2`（默认运行期检测 SHA-NI，纯 Rust，不启用 `asm`）。

| 场景 | 旧（自研标量） | sha2 0.10.9 候选 | 结论/投影 |
|:-----|-----:|-----:|:-----|
| 1.3GB mmap 整块 `update+finalize` 中位 | 3853.34ms | 632.99ms | 6.09× |
| 1.3GB 1MiB 分块中位 | 3829.17ms | 627.72ms | 6.10× |
| 1.3GB 64KiB / 4KiB 分块中位 | 3889.35 / 3833.00ms | 677.73 / 626.50ms | 5.74× / 6.12× |
| `sha256_hex` x100k 空/3B/63B/64B/65B/1KiB | 50.34/53.45/71.91/76.25/73.75/354.88ms | 33.87/36.96/40.40/43.13/40.97/85.43ms | 1.45–4.15×，无回退 |
| 流式 1MiB x20 分段 1/63/64/65/1023B | 129.54/63.55/65.34/63.28/60.89ms | 44.39/12.50/10.50/12.45/9.86ms | 2.9–6.2× |
| `force-soft` 软件 fallback 1.3GB 整块 | 3899.73ms | 3102.01ms | 1.24× 更快，无回退 |
| `inspect_log_file` 1.3GB | 4048.36ms | 投影 ≈907.7ms（632.99 + 非SHA 274.75） | 约 4.46×（Phase 2 实测） |
| `convert_log_file_snapshot` 1.3GB | 19093.71ms | 投影 ≈6.2s（4 次全文件 SHA 估算） | 约 3×（Phase 2 实测） |
| `file_content_fingerprint` 1.3GB / 544KiB 采样哈希 | 1.7437ms / 1.7094ms | 投影 ≈0.306ms / 0.2713ms | 哈希采样 6.30× |
| 30 个 115KB gz 热缓存 `materialize_gzip` / 指纹哈希 | 13.2375ms / 10.4573ms | 投影 ≈4.44ms / 1.6559ms | 约 2.98× / 6.26× |

候选 0.11.3 对照：1.3GB 整块 625.14ms / 1MiB 626.79ms（与 0.10.9 差约 1.3%），但会并行引入 `digest 0.11` 等第二套依赖；0.10.9 传递依赖已在现有 `Cargo.lock`，仅新增 `sha2` 条目。跨平台检查：`sha2 0.10.9` + `x86_64-unknown-linux-musl` 构建、`x86_64-pc-windows-gnu` `cargo check` 通过，无 C/汇编工具链。Phase 2 将替换封装并追加实现后同轮 `inspect_log_file`/convert/fingerprint/gzip 热缓存实测结果；临时项目/fixture 已清理不入库；未改生产/测试代码、依赖、版本号。

## SHA-256 硬件加速实现后复测（2027-01-01，Phase 2）

环境同 Phase 1：WSL2 Linux `6.6.87.2-microsoft-standard-WSL2` x86_64，16 逻辑 CPU，11GiB RAM，`rustc 1.101.0`/`cargo 1.101.0`，CPU flags 含 `sha_ni`；fixture `/tmp/opencode/large_test.log`（1,311,409,579 字节 / 22,919,353 行，SHA-256 `f893cda0205160ec510cef0494d4c47198a75e8a0e4ea3f66e3a837f531126c0`）、544KiB 采样文件 `/tmp/opencode/p2_fixtures/sample_544k.bin`（557,056 字节）、30 个约 115KB gzip（117,821–117,822 字节）。命令：临时独立项目 `/tmp/opencode/sha256_bench_p2`（path 依赖 `crates/loglayer-core`）在实现前构建旧二进制 `/tmp/opencode/sha256_bench_old`、实现后构建新二进制 `/tmp/opencode/sha256_bench_new`，分别执行 `big|small|stream|inspect|fingerprint|gz|convert`；每个 bench 预热 1 次后 3 轮（small、stream、gz 为 5 轮，1.3GB fingerprint 10 轮，544KiB fingerprint 20 轮）取中位数；页缓存热；`convert` 每轮删除输出目录后执行（含写盘/fsync）；临时程序/fixture 已全部清理不入库。

### 1.3GB mmap 哈希与 inspect / convert（旧/新同轮，原始值 ms）

| 场景 | 旧中位 | 旧原始值 | 新中位 | 新原始值 | 加速 |
|:-----|-----:|:-----|-----:|:-----|-----:|
| 整块 1.3GB `update+finalize` | 3821.3969 | [3815.5, 3821.397, 3853.11] | 629.3525 | [614.76, 636.197, 629.352] | **6.07×** |
| 1MiB 分块 1.3GB | 3824.0487 | [3796.501, 3880.956, 3824.049] | 622.9767 | [622.977, 629.897, 620.997] | **6.14×** |
| 64KiB 分块 1.3GB | 3839.8686 | [3951.981, 3822.1, 3839.869] | 633.5627 | [626.84, 634.216, 633.563] | **6.06×** |
| 4KiB 分块 1.3GB | 3854.9666 | [3823.063, 3854.967, 3875.725] | 630.3284 | [621.004, 630.328, 634.953] | **6.12×** |
| `inspect_log_file` 1.3GB | 4158.9167 | [4150.055, 4186.498, 4158.917] | 899.1734 | [899.173, 886.809, 900.145] | **4.63×**（目标 ≥4×、≤1s） |
| `convert_log_file_snapshot` 1.3GB | 19630.3731 | [19630.373, 18904.503, 22631.827] | 5928.9547 | [6196.363, 5928.955, 5828.592] | **3.31×** |

说明：`inspect` 旧/新摘要均为 `f893cda0...c0`；`convert` 旧/新 `output_sha256` 长度均 64，代码路径 4 次全文件 SHA（预检输入、转换输入、转换输出、`verify_derived_output` 输出校验）；convert 旧第 3 轮出现 22.63s 抖动，中位仍明显低于基线。全部目标达成：1.3GB hash ≥5×（实测 6.06–6.14×）、inspect ≥4×（≤1s）。

### 指纹与 gzip 热缓存（原始值 ms）

| 场景 | 旧中位 | 旧原始值 | 新中位 | 新原始值 | 加速/结论 |
|:-----|-----:|:-----|-----:|:-----|:-----|
| `file_content_fingerprint` 1.3GB | 1.5841 | [1.566, 1.591, 1.578, 1.567, 1.65, 1.7, 1.584, 1.626, 1.57, 1.557] | 0.3018 | [0.342, 0.302, 0.326, 0.299, 0.296, 0.295, 0.304, 0.297, 0.302, 0.296] | **5.25×**（摘要均 `1a081023...e26e0`） |
| `file_content_fingerprint` 544KiB | 1.5650 | [1.565, 1.613, 1.532, 1.553, 1.757, 1.605, 1.609, 1.564, 1.572, 1.641, 1.627, 1.596, 1.557, 1.553, 1.65, 1.562, 1.562, 1.53, 1.535, 1.547] | 0.3026 | [0.298, 0.32, 0.308, 0.312, 0.301, 0.3, 0.303, 0.302, 0.299, 0.303, 0.311, 0.314, 0.364, 0.323, 0.298, 0.298, 0.298, 0.308, 0.299, 0.3] | **5.17×**（摘要均 `351f1492...3b75`） |
| 30 个 115KB gz 热缓存 `materialize_gzip` | 12.1707 | [12.171, 11.833, 11.944, 13.142, 13.67] | 3.6373 | [3.868, 3.541, 3.642, 3.637, 3.588] | **3.35×**（目标 ≥2.5×） |
| 30 个 gz `file_content_fingerprint` | 11.4807 | [11.901, 11.544, 11.481, 11.284, 11.405] | 2.0394 | [2.041, 2.114, 1.91, 1.871, 2.039] | **5.63×** |

说明：30 个 gz 热缓存的派生缓存文件名 `GZ warmed path0="9fcb2cd25f19af0c-6dc9a8c35e5e.log"` 旧/新二进制完全一致，证明 `source_ids_with_key` 内容哈希快照未变、旧缓存无需迁移。sha2 后 544KiB 采样整调用 0.3026ms 中固定 open+33 次 seek/read 开销约 34µs（约 11%）仍非主导；30 gz 热缓存实测新总耗时 3.6373ms 中指纹 2.0394ms、非指纹固定开销约 1.5979ms（约 43.9%，受每文件 open/锁/路径解析等影响），旧同轮总耗时 12.1707ms 中指纹 11.4807ms、非指纹约 0.69ms；目标已达成。

### 小数据/流式微基准（`sha256_hex` x100k 与 1MiB x20，原始值 ms）

| 场景 | 旧中位 | 旧原始值 | 新中位 | 新原始值 | 加速 |
|:-----|-----:|:-----|-----:|:-----|-----:|
| `sha256_hex` x100k 0B | 50.8618 | [53.276, 50.605, 50.862, 52.038, 50.544] | 33.7176 | [33.897, 33.397, 33.944, 33.637, 33.718] | 1.51× |
| `sha256_hex` x100k 3B | 52.7460 | [53.243, 52.273, 53.322, 52.483, 52.746] | 36.3578 | [36.382, 36.174, 36.757, 36.135, 36.358] | 1.45× |
| `sha256_hex` x100k 63B | 75.2814 | [75.281, 77.26, 77.248, 72.763, 74.895] | 40.6839 | [40.46, 42.771, 40.684, 41.291, 39.703] | 1.85× |
| `sha256_hex` x100k 64B | 74.8471 | [78.749, 74.847, 74.413, 74.288, 75.551] | 43.9371 | [43.937, 42.252, 44.563, 43.339, 45.039] | 1.70× |
| `sha256_hex` x100k 65B | 72.8763 | [72.876, 73.764, 73.898, 70.953, 70.683] | 42.8507 | [40.567, 43.05, 40.081, 43.564, 42.851] | 1.70× |
| `sha256_hex` x100k 1024B | 358.2935 | [361.278, 363.136, 356.293, 348.444, 358.294] | 84.6152 | [84.912, 84.546, 84.615, 84.178, 85.326] | 4.23× |
| 流式 1MiB x20 1B 段 | 131.5242 | [133.295, 131.524, 124.75, 127.173, 133.655] | 68.5972 | [68.597, 74.857, 68.294, 72.395, 68.044] | 1.92× |
| 流式 1MiB x20 63B 段 | 65.2236 | [66.15, 65.093, 65.986, 65.118, 65.224] | 12.5522 | [12.367, 12.552, 12.752, 12.404, 13.071] | 5.20× |
| 流式 1MiB x20 64B 段 | 61.9309 | [64.363, 65.27, 60.491, 61.931, 59.969] | 10.5238 | [10.441, 10.448, 10.524, 11.181, 11.183] | 5.88× |
| 流式 1MiB x20 65B 段 | 63.9997 | [63.181, 63.602, 64.0, 64.692, 69.744] | 12.5366 | [13.104, 12.319, 12.537, 12.72, 12.297] | 5.11× |
| 流式 1MiB x20 1023B 段 | 61.9615 | [65.648, 60.315, 61.398, 65.519, 61.961] | 9.9975 | [9.96, 9.834, 9.997, 10.92, 10.648] | 6.20× |

### 强制软件 backend（`force-soft`）与验证证据

- 临时外部项目 `/tmp/opencode/sha256_force_soft`（`loglayer-core` path 依赖 + `sha2 = { version = "0.10.9", features = ["force-soft"] }`，Cargo 特性统一启用软件 backend，已清理）：known vectors/Clone/1.3GB 摘要 `f893cda0...c0` 全部正确；1.3GB 整块 4 轮（第 0 轮预热）原始 `[3227.2039, 3174.1278, 3123.8726, 3165.2577]`ms，中位（后 3 轮）3165.2577ms（raw [3174.128, 3123.873, 3165.258]）——约为硬件新路径 629.35ms 的 5.0× 耗时，证明实际走软件分支；较旧标量 3821.40ms 仍快 1.21×，无回退。
- ATDD 红证据（实现前仅加测试、不改 Cargo/实现，`cargo test -p loglayer-core --lib sha256`）：`error[E0432]: unresolved import sha2 --> crates/loglayer-core/src/sha256.rs:373:13 (use sha2::{Digest, Sha256 as Sha2Sha256};)`，编译失败 exit 101；加 `sha2 = "0.10.9"` 与薄封装后 9 个 sha256 测试全绿（known vectors/全长度 0..=130/大输入/任意分片/Clone 中间状态/Default/并发/指纹采样/`inspect_log_file`+转换哈希对拍）。
- 验证：`cargo check --workspace` 通过；`cargo test --workspace` 全绿（core lib 202、encoding_allocations 1、parity_harness 6、streaming_validation_memory 1、loglayer-local 176、local integration 3+1+1、protocol 11）；`npm run protocol:check` 通过；`cargo check --release --target x86_64-unknown-linux-musl` 通过；`cargo check --release --target x86_64-pc-windows-gnu` 通过（仅既有 `managed_dir.rs:65 unused_mut` warning）。`Cargo.lock` 仅新增 `sha2 0.10.9` 条目与 `loglayer-core` 依赖边，无第二套 digest/cpufeatures。
- 既有偶发测试 `host::tests::coordinate_and_display_commands_reject_stale_source_before_watch_refresh` 在多次全量运行中曾因 `/tmp` 同大小原地改写 `mtime_ns`/`ctime_ns` 同 tick（本机实测 200 对连续写有 195 对时间戳完全相同）返回 Current 而失败；该测试单测复跑 9/10 通过（另 1 次 SIGBUS）、随后 `cargo test --workspace` 全绿（176 passed, 0 failed）；与 SHA-256 改动无关（第 7 轮已记录同款抖动），未修改 host/state 代码。

## 图层统计视觉-only 缓存复用性能优化（2027-01-01，Phase 2）

环境：WSL2 Linux x86_64，13th Gen Intel Core i5-13400（16 逻辑 CPU / 8 核），11GiB RAM；Node `v24.24.0`；`/tmp/opencode/large_test.log`（1,311,409,579 字节 / 22,919,353 行）；宿主默认 worker=4。同轮对比旧二进制（Phase 2 改造前，`/tmp/opencode/loglayer_stats_old`）与新二进制（改造后，`/tmp/opencode/loglayer_stats_new`），命令 `node /tmp/opencode/stats_phase2_bench.mjs <bin> /tmp/opencode/large_test.log 3`，每场景 3 轮原始值（页缓存热；`open_file` 旧 1874.3ms / 新 296.8ms）。口径：每个 `apply_view` 的 RPC ack（`ackMs`）、ack 到对应 `statsFinished`（`ackToStatsMs`）、宿主进程 `/proc/<pid>/stat` `utime+stime` 增量（`cpuMs`，100Hz tick）；首次 `StatsFinished` 完成后依次测视觉-only 与依赖变化；临时脚本/二进制/输出已清理不入库。

### 视觉-only 缓存命中（同轮旧/新，3 轮中位与原始值 ms）

| 场景 | 旧 ack | 旧 ackToStats（原始） | 旧 CPU（原始） | 新 ack | 新 ackToStats（原始） | 新 CPU（原始） | 结果 |
|:-----|------:|:---------------------|:---------------|------:|:---------------------|:---------------|:-----|
| first_view_highlight | 41.9 | 822.5 [822.5,865.5,815.8] | 3430.0 [3330,3630,3430] | 41.4 | 774.0 [906.8,774,672.3] | 3270.0 [3610,3270,2850] | 首次仍扫描（预期）；同源同键复用在此后生效 |
| visual_color | 43.7 | 626.5 [626.5,602.3,816.5] | 2670.0 [2670,2570,3440] | 41.4 | 0.0 [0,0,0] | 0.0 [0,0,0] | 命中无重扫；目标 ≤50ms/≤100ms 达成（≥10×） |
| visual_opacity | 45.2 | 626.6 [626.6,604.6,814.9] | 2660.0 [2660,2590,3420] | 43.6 | 0.0 [0,0,0] | 0.0 [0,0,0] | 命中无重扫；目标 ≤50ms/≤100ms 达成（≥10×） |
| visual_name | 44.7 | 810.0 [810,818.6,806.5] | 3410.0 [3410,3440,3400] | 43.5 | 0.0 [0,0,0] | 0.0 [0,0,0] | 命中无重扫；目标 ≤50ms/≤100ms 达成（≥10×） |
| repeat_same | 44.9 | 825.9 [808.2,825.9,827.9] | 3400.0 [3400,3270,3470] | 43.7 | 0.0 [0,0,0] | 0.0 [10,0,0] | 命中无重扫；目标 ≤50ms/≤100ms 达成（≥10×） |
| visual_level_present_color | 43.4 | 1152.2 [1152.2,1100,1180.6] | 4680.0 [4770,4500,4680] | 43.2 | 0.0 [0,0,0] | 0.0 [0,0,0] | 命中无重扫；目标 ≤50ms/≤100ms 达成（≥10×） |
| visual_search_present_color | 43.7 | 1372.8 [1372.8,1350.9,1477.7] | 5490.0 [5490,5480,5770] | 43.3 | 0.0 [0,0,0] | 0.0 [0,0,0] | 命中无重扫；目标 ≤50ms/≤100ms 达成（≥10×） |

说明：新二进制视觉-only 命中 `ackToStatsMs` 中位 0.0ms（异步事件不晚于 RPC ack 到达），宿主 CPU 0–10ms（10ms tick 分辨率）相对旧基线 2.57–5.49 CPU 秒降低 >250×；`ackMs` 两侧均约 41–45ms（同一测量脚本的 RPC/事件循环下界；旧新同轮无回归）。`visual_level_present_color` 旧基线 1152.2ms/4680ms，`visual_search_present_color` 旧基线 1372.8ms/5490ms，新均命中零扫描。

### 统计依赖变化（同轮旧/新，必须重算且 payload 正确；3 轮中位 ms）

| 场景 | 旧 ack | 旧 ackToStats | 旧 CPU | 新 ack | 新 ackToStats | 新 CPU | counts（旧=新） |
|:-----|------:|-------------:|------:|------:|-------------:|------:|:----------------|
| dep_query | 43.6 | 670.5 | 2860.0 | 43.9 | 579.4 | 2370.0 | h1=22919353 |
| dep_case | 44.9 | 785.0 | 3310.0 | 44.1 | 676.6 | 2840.0 | h1=0 |
| dep_regex | 42.5 | 842.5 | 3490.0 | 42.8 | 883.5 | 3660.0 | h1=7639785 |
| dep_wholeword | 44.9 | 922.6 | 3860.0 | 43.8 | 896.0 | 3750.0 | h1=3819892 |
| dep_highlight_plus_level | 45.0 | 1130.6 | 4770.0 | 43.8 | 1152.4 | 4770.0 | h1=3819892, lv1=3819892 |
| dep_search_query | 43.7 | 1425.6 | 5860.0 | 43.9 | 1391.5 | 5730.0 | h1=3819892, lv1=3819892, search=3819892 |
| dep_search_flag | 43.9 | 1408.8 | 5800.0 | 43.9 | 1412.2 | 5810.0 | h1=3819892, lv1=3819892, search=0 |
| dep_level_levels | 44.7 | 1422.0 | 5660.0 | 43.9 | 1478.5 | 6100.0 | h1=3819892, lv1=7639785, search=0 |

说明：依赖变化均仍实际执行全文件统计扫描（新 `ackToStats` 0.58–1.48s、宿主 CPU 2.37–6.10 CPU 秒），旧/新各场景计数逐项相同，证明 query/大小写/正则/整词/LEVEL/search 变化未被缓存误拦截；计划相关场景 `ackMs` 首轮含一次性计划扫描（约 0.7–1.0s），后续轮次命中计划缓存约 43ms，与旧一致。
