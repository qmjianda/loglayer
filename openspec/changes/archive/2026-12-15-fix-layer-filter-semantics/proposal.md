# Proposal

## Why

两个处理图层的结果与用户配置的语义不一致：

- `RANGE` 用图层内部自增计数判断行号，但管线把 native 过滤层（FILTER/LEVEL）统一放在 logic 层之前执行。只要存在其它过滤层，RANGE 实际保留的是“过滤后第 N 行”，而不是用户填写的物理行号；相同的图层组合因顺序不同还会得到不同结果。
- `LEVEL` 过滤用未转义、无词边界的 `INFO|WARN|...` 正则，`INFORMATION`、`debugging` 等行会被误命中；而同一图层的统计查询使用 `\b` 且大小写敏感，导致过滤结果与图层计数不一致。后端 schema 的等级选项与默认值缺少 `TRACE`，但前端渲染器、级别统计与快速筛选都支持 TRACE。

## What Changes

- `RangeLayer.filter_line` 优先使用管线传入的物理行索引（0-based）换算 1-based 行号；仅在无索引的直接调用场景回退内部计数，保证组合与顺序无关。
- `LevelLayer` 的 rg 过滤与统计查询统一为“转义后的整词、大小写不敏感”匹配；schema 选项与默认值加入 `TRACE`。
- 更新 README 中英文的 LEVEL 能力说明（含 TRACE）。
- 新增集成级验收测试覆盖：RANGE 与 FILTER 组合/顺序、LEVEL 整词与大小写、空选择、统计查询一致性、schema TRACE。
- 不改变其它图层语义、不引入依赖、不做版本变更。

## Capabilities

### New Capabilities

- `layer-filter-semantics`: 处理图层的行号与等级匹配语义（物理行号、整词、大小写、TRACE、统计一致）。

### Modified Capabilities

（无）

## Impact

- 后端：`backend/loglayer/builtin/range.py`、`backend/loglayer/builtin/level.py`、`backend/loglayer/bridge/workers.py`
- 测试：`tests/unit/test_layer_filter_semantics.py`
- 文档：`README.md`
