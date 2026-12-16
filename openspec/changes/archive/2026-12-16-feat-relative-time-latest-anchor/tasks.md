# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `tests/unit/test_relative_time_anchor.py`：
  - `latest` 以日志最大时间戳（非最后一行）计算 cutoff，乱序/缺失行过滤正确；
  - 通过真实 PipelineWorker 对历史日志筛选最近 N 小时；
  - 无时间戳/非法 anchor 为 no-op；exclude_older=false 保持全保留；
  - 缓存跨调用复用并在追加行后增量更新最大时间戳。
- [x] 1.2 前端 `layerValidation.test.ts` 与 `FilterBar.test.tsx` 增加 anchor 校验/摘要用例。
- [x] 1.3 运行目标测试确认失败（红）。

## 2. 实现

- [x] 2.1 `RelativeTimeFilterLayer` 增加 `anchor` schema、严格校验与 `prepare_reader` 计算最新时间戳（含缓存增量）。
- [x] 2.2 `PipelineWorker` 在逐行消费前调用层 reader 准备钩子；`latest` 在 watch 纯尾部追加时禁用 fast_append 并全量重算。
- [x] 2.3 前端校验 `anchor` 并展示过滤条摘要；未知值提示错误。

## 3. 验证与收尾

- [x] 3.1 目标测试先红后绿；全量 `python3 -m pytest -q` 连续两次通过
- [x] 3.2 `ruff check backend tests tools`；前端 `npx vitest run`、`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build`
- [x] 3.3 `openspec-cn validate relative-time-latest-anchor --strict` 并归档
