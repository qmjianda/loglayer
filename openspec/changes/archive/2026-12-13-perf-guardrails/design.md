# Design

## Context

现有 `test_time_filter_performance.py` 已断言相同缓存下 `TimeRangeIndex.build` 只调用一次，但没有断言第二次查询不再 `read_line`。watch 侧 `test_append_uses_incremental_range_and_line_base` 只断言 `BoundedInput.begin == old_size`，没有证明底层句柄没有回读历史。

`BoundedInput` 是 feeder 线程 + `subprocess.Popen(stdin=PIPE)`；用计数句柄包装内存数据即可精确记录每次 `read` 的区间。

## Decisions

1. **测试-only 变更**
   - 生产代码已经满足契约；本次只固化行为，降低后续 `PipelineWorker` / `TimeRangeIndex` 重构的回归风险。

2. **`CountingHandle` 验证 BoundedInput**
   - 实现 `seek/read`，记录每次 `(start, end)`。
   - 用 `python -c "sys.stdout.buffer.write(sys.stdin.buffer.read())"` 作为消费者，断言输出切片与读取区间。
   - 不依赖真实 rg 或大文件。

3. **`CountingReader` + 计数 build 验证时间索引**
   - 复用 `TimeLayer.build_prefilter(reader, cache=cache)`。
   - 使用 3000 行、块大小 1024：第一次查询后记录 `read_line` 次数；第二次查询后断言 `TimeRangeIndex.build` 调用次数为 0，且新增 `read_line` ≤ 1024（只扫描候选块，不是全文件）。
   - 断言查询结果仍正确，避免“缓存命中但结果错”。

4. **CI 快速步骤**
   - 在 backend job 的完整 pytest 之前增加：
     `python -m pytest tests/unit/test_perf_guardrails.py -q`
   - 目标 <5s；失败时先于全量测试暴露性能契约回归。

## Test Strategy

- 新增 `tests/unit/test_perf_guardrails.py`（2 个测试）。
- 本地 `pytest` 全量回归；CI 步骤由配置契约测试间接保证存在。
- 不引入 wall-clock 阈值，避免 CI 抖动。

## Risks / Trade-offs

- **测试-only 无“先红”**：现有行为已满足契约，测试首次运行可能直接绿；这是回归护栏而非新功能，验收标准是“契约被固化且全量测试通过”。
- **`BoundedInput` 线程时序**：用 `bounded.finish()` join feeder，避免竞态。
- **时间索引实现变化**：若未来引入不同的缓存层，测试需同步调整；这正是护栏的意图。
