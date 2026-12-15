# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `tests/unit/test_relative_time_invalid_config.py`：
  - unit 为 weeks/空/大写时 no-op；
  - value 为 0、-1、abc、nan、inf 时 no-op；
  - 合法配置仍按 cutoff 过滤；
  - reset 不把非法配置变成 1 小时。
- [x] 1.2 运行目标测试确认失败（红）。

## 2. 实现

- [x] 2.1 `_calculate_cutoff` 严格校验并设置 active 状态，非法时 no-op。
- [x] 2.2 `filter_line` 在未 active 时返回 True；合法行为不变。

## 3. 验证与收尾

- [x] 3.1 目标测试先红后绿；全量 `python3 -m pytest -q` 连续两次通过
- [x] 3.2 `ruff check backend tests tools`
- [x] 3.3 `openspec-cn validate relative-time-config-safety --strict` 并归档
