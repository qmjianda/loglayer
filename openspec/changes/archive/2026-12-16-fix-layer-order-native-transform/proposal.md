# Proposal

## Why

1. `TransformLayer` 基类缺少管线要求的 `stage = logic`、`reset()` 与 `filter_line()`，启用任何 TRANSFORM 图层（内置 ReplaceLayer 或插件）都会在管线中抛 `AttributeError`。
2. 管线把所有 native 过滤层提前到所有 logic（含 TRANSFORM）之前执行，用户把 TRANSFORM 拖到 native FILTER/LEVEL 之前时，后续 native 过滤实际检查的是未转换的原始文本，违反“拖拽排序后按新顺序执行”的规范。

## What Changes

- `TransformLayer` 补齐 `stage = LOGIC`、`reset()`（无状态）与 `filter_line()`（不改可见性返回 True）。
- 为内置 native 过滤层（FILTER/LEVEL）提供与 ripgrep 开关一致的 Python 判定 `filter_line` 与 `supports_python_filter` 标记。
- `PipelineWorker` 检测“TRANSFORM 之后存在受支持的 native 过滤层”时切换到有序逐行管线：所有处理层严格按配置顺序执行（transform 修改内容，native 用 Python 判定），并禁用时间预过滤；其它情况保持现有 rg 快速路径不变。
- 新增 TransformLayer 管线回归、native 过滤按序执行（FILTER/LEVEL）、Python 判定语义测试。

## Capabilities

### New Capabilities

- `layer-order-execution`: 处理层（含 native 与 transform）按配置顺序执行的语义与转换层管线生命周期。

### Modified Capabilities

（无）

## Impact

- 后端：`backend/loglayer/core.py`、`backend/loglayer/builtin/filter.py`、`backend/loglayer/builtin/level.py`、`backend/loglayer/bridge/workers.py`
- 测试：`tests/unit/test_layer_order_execution.py`
