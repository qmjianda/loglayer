# Proposal

## Why

性能约束目前主要靠 1.3GB 手动基准与 wall-clock 断言，CI 中的 `benchmark_guard.py` 只覆盖裸 mmap 索引，不覆盖 watch 增量读取与时间索引复用。后续拆分 `PipelineWorker` / `LogViewer` 时，缺少“只读新增区间”“二次查询不再读行”的确定性护栏，容易出现 O(file) 回退却仍全绿。

## What Changes

- 新增 `tests/unit/test_perf_guardrails.py`：
  - `BoundedInput` 只读取 `[start, end)`，不读已确认的历史行；
  - 同一时间索引缓存下，第二次查询不重建索引、不再次读行。
- CI 后端 job 在完整 pytest 之前先运行该 guard（<5s），让性能契约快速失败。
- 不修改生产代码；护栏固化现有行为，供后续重构回归。

## Capabilities

### New Capabilities

- `performance-guardrails`: 确定性性能契约（watch 增量读取范围、时间索引复用）及其 CI 快速验证。

### Modified Capabilities

（无）

## Impact

- 新增 `tests/unit/test_perf_guardrails.py`
- `.github/workflows/ci.yml` 增加一个快速 guard step
- 不改变运行时行为与接口
