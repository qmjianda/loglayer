# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `tests/unit/test_time_filter_layer_config.py`：默认空边界 no-op、registry schema 默认空、iso/standard/unix/auto/未知格式回退、单边边界；运行确认失败（红）。
- [x] 1.2 `frontend/src/components/FilterBar.test.tsx`：自定义时间层起止摘要（留空不限），无边界回退图层名；运行确认失败（红）。

## 2. 实现

- [x] 2.1 `TimeLayer` / `TimeRangeFilterLayer` 起止默认值改空并加“留空表示不限”提示；`TimeLayer` 显示名“自定义时间范围”。
- [x] 2.2 `TimeRangeFilterLayer._compile_patterns` 按 `time_format` 选择模式，未知值回退 auto。
- [x] 2.3 前端 `LAYER_SHORT_NAMES` 补时间类型简称；FilterBar 自定义时间层展示起止摘要、无边界显示图层名。

## 3. 验证与收尾

- [x] 3.1 相关 pytest/vitest 先红后绿；`python3 -m pytest -q` 与 `npm test` 全绿
- [x] 3.2 `ruff check backend tests tools`、`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build`
- [x] 3.3 `openspec-cn validate fix-time-filter-defaults-format --strict` 并归档
