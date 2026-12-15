# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `tests/unit/test_time_layer_pattern.py`：
  - 无捕获组 `\d{4}-\d{2}-\d{2}` + `%Y-%m-%d` 直接 `filter_line` 不抛错且范围内保留。
  - 通过 `PipelineWorker` 处理同一图层（走时间索引）得到相同可见行。
  - 有捕获组的正则结果不变。
- [x] 1.2 运行目标测试确认失败（红）。

## 2. 实现

- [x] 2.1 `TimeLayer` 增加统一时间戳文本提取（group1 / group0）。
- [x] 2.2 `TimeRangeIndex._read_key` 与 `query` 使用同一规则。
- [x] 2.3 更新字段 info 文案。

## 3. 验证与收尾

- [x] 3.1 目标测试先红后绿；全量 `python3 -m pytest -q` 连续两次通过
- [x] 3.2 `ruff check backend tests tools`
- [x] 3.3 `openspec-cn validate fix-time-layer-capture-group --strict` 并归档，主规范纳入同一 PR
