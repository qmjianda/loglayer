# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `tests/unit/test_layer_filter_semantics.py`：
  - RANGE 1-3 + FILTER 命中物理 4-6 行 → 空；RANGE 3-4 + FILTER 命中 1/2/5/6 行 → 空；FILTER ERROR + RANGE 1-3 → 物理交集；交换图层顺序结果一致。
  - LEVEL `levels=["INFO"]` 只命中整词 INFO（大小写不敏感），不命中 `INFORMATION`/`debugging`；空选择隐藏全部。
  - LEVEL `stats_query` 与过滤语义一致（整词、大小写不敏感）；StatsWorker 计数与管线可见行数一致。
  - LayerRegistry 的 LEVEL ui_schema 选项与默认值包含 TRACE。
- [x] 1.2 运行目标测试确认失败（红）。

## 2. 实现

- [x] 2.1 `RangeLayer.filter_line` 使用 `index + 1` 作为物理行号，`index < 0` 时回退计数。
- [x] 2.2 `LevelLayer` rg 参数与 stats_query 改为转义整词、大小写不敏感；inputs 增加 TRACE 并加入默认值。
- [x] 2.3 `workers._levels_stats_config` 兼容路径同步为整词、大小写不敏感。
- [x] 2.4 README 中英文 LEVEL 说明加入 TRACE。

## 3. 验证与收尾

- [x] 3.1 目标测试先红后绿；全量 `python3 -m pytest -q`
- [x] 3.2 `ruff check backend tests tools`
- [x] 3.3 `openspec-cn validate fix-layer-filter-semantics --strict` 并归档，主规范纳入同一 PR
