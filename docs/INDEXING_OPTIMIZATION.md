# 索引实现与性能基线

本文记录 LogLayer 当前的行索引实现、实测基线与已否决方案。性能数字以
`docs/BENCHMARKS.md` 为准；修改索引路径前先复现基线，不要引用未落地的估算。

## 当前实现

`backend/loglayer/bridge/workers.py` 的 `IndexingWorker.run`：

- 单线程扫描 `mmap`，`re.finditer(b"\n", mmap)` 找换行；
- 行偏移写入 `array('Q')`，首项固定为 0；
- 每扫描 100 万行通过 `progress` 信号上报一次百分比；
- 扫描完成后一次性 `finished.emit(offsets)`，无 preview/partial 两阶段；
- 文件未变化时由元数据缓存直接复用索引，二次打开不再扫描。

实现刻意保持单线程、零额外依赖：1.3GB 文件的一次完整索引已低于 3 秒，
并行化收益不足以抵消进程/IPC/内存成本。

## 实测基线

参考环境与 fixture 详见 `docs/BENCHMARKS.md`：Linux/WSL2，`large_test.log`
1,311,409,579 bytes，22,919,353 行。

| 方法 | 耗时 |
| --- | ---: |
| `fast_indexing`（`re.finditer`，当前实现） | 2.746 s |
| `current_indexing`（threaded 对照） | 4.265 s |
| `regex_all_offsets`（`findall` 对照） | 7.466 s |

复现：

```bash
# 首次生成 1.3GB fixture（gitignored）
python tests/benchmarks/gen_big_file.py

# 索引方法对比
python tests/benchmarks/benchmark_indexing.py
```

轻量 CI 护栏见 `tests/benchmarks/perf_guard.py` 与 `npm run e2e` 前置检查；
大文件基准仍需手动运行，不与 CI 的 50,000 行确定性 fixture 混用口径。

## 已否决方案

| 方案 | 否决原因 |
| --- | --- |
| multiprocessing 分块扫描 | 进程启动/IPC/结果合并成本高；单线程单遍扫描已 ~2.7s，收益不足以抵消复杂度与内存翻倍风险 |
| numpy `frombuffer` | 新增运行时依赖；对 mmap 全量拷贝会额外占用约 1.3GB，且当前纯 Python 扫描已满足基线 |
| 惰性/增量索引 | 随机访问、搜索、跳转与总行数展示都需要完整偏移；会把简单的一次性索引变成多状态机 |
| ctypes 逐字节扫描 | 纯 Python 循环更慢；直接内存扫描的边界/平台风险高于收益 |

## 相关文档

- `docs/BENCHMARKS.md`：索引、搜索、时间过滤的完整实测数据与复现方式。
- `docs/TECHNICAL_DECISIONS.md`：历史架构决策（冻结只读）。
