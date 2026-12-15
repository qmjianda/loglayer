# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `tests/unit/test_relative_time_exclude_older.py`：
  - cutoff 之前/之后的行在 exclude_older=true 下分别为 False/True；
  - exclude_older=false 下旧行与新行均 True；
  - 无时间戳行 true 时 False、false 时 True；
  - 非法配置仍整体 no-op。
- [x] 1.2 运行目标测试确认失败（红）。

## 2. 实现

- [x] 2.1 filter_line 根据 exclude_older 决定早于 cutoff 的行是否排除。
- [x] 2.2 保持缺失时间戳与非法配置语义。

## 3. 验证与收尾

- [x] 3.1 目标测试先红后绿；全量 `python3 -m pytest -q` 连续两次通过
- [x] 3.2 `ruff check backend tests tools`
- [x] 3.3 `openspec-cn validate relative-time-exclude-older --strict` 并归档
