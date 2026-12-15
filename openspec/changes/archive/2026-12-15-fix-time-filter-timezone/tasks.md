# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `tests/unit/test_time_filter_timezone.py`：
  - `Z` 边界被解析并生效；`Z`/偏移日志行按同一时刻比较。
  - `+08:00` 边界与 `Z`/`+08:00` 日志行等价；范围外排除。
  - 毫秒边界按毫秒比较；逗号毫秒行可解析。
  - 13 位 Unix 毫秒时间戳保留毫秒；10 位秒级仍可用。
  - `RelativeTimeFilterLayer` 可解析 `Z`/偏移行并按 cutoff 比较。
- [x] 1.2 `frontend/src/utils/layerValidation.test.ts`：接受 `Z`、`±HH:MM`、逗号毫秒、带时区毫秒；仍拒绝非法日期/时间。先确认失败（红）。

## 2. 实现

- [x] 2.1 `time_range.py` 增加统一 `_parse_timestamp`（候选格式 + AWARE→UTC naive）并用于两个图层。
- [x] 2.2 扩展内置时间戳正则：ISO/标准支持逗号毫秒与时区；Unix 优先 13 位并加数字边界。
- [x] 2.3 `_parse_datetime` 支持时区/毫秒边界并归一化；`set_time_range` 同步。
- [x] 2.4 前端 `isValidTimeBound` 支持上述格式并严格校验日期字段。

## 3. 验证与收尾

- [x] 3.1 目标 pytest/vitest 先红后绿；全量 pytest、tsc/lint/format/build 通过
- [x] 3.2 `ruff check backend tests tools`
- [x] 3.3 `openspec-cn validate fix-time-filter-timezone --strict` 并归档，主规范纳入同一 PR
