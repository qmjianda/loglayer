# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `tests/unit/test_layer_order_execution.py`：
  - 单独 TRANSFORM 图层经 PipelineWorker 不报错且全部行可见；
  - `[TRANSFORM, native FILTER]` 按转换后内容过滤；`[native FILTER, TRANSFORM]` 按原始内容过滤；
  - `[TRANSFORM, native LEVEL]` 按转换后内容匹配等级；
  - 多段 transform/native 交错顺序正确；
  - FILTER/LEVEL Python 判定语义（大小写、整词、invert、空 LEVEL）。
- [x] 1.2 运行目标测试确认失败（红）。

## 2. 实现

- [x] 2.1 `TransformLayer` 补齐 stage/reset/filter_line；内置 FILTER/LEVEL 增加 `supports_python_filter` 与 Python `filter_line`。
- [x] 2.2 `PipelineWorker` 增加有序回退路径，保持常规 rg 快速路径不变。
- [x] 2.3 预过滤在有序模式下禁用，watch 增量？保持兼容。

## 3. 验证与收尾

- [x] 3.1 目标测试先红后绿；全量 `python3 -m pytest -q` 连续两次、ruff
- [x] 3.2 前端 gates/build 或确认无前端改动；性能护栏确认通过
- [x] 3.3 `openspec-cn validate layer-order-execution --strict` 并归档
