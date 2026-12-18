# Design

## Context

`InputMapper` 通用渲染动态表单；range 控件用于 HIGHLIGHT/ROWTINT/JSON_FIELD_HIGHLIGHT 的 opacity。`||` 将合法 0 视为缺失，也忽略 schema 默认值。后端 RangeInput default min=0 max=100 value=100；rowtint/JSON 高亮 schema 为 min=5 max=50 value=20。

## Decisions

- 在 case 内定义 `min/max`（默认 0/100）、`fallback`（有限 field.value 否则 100）和 `raw`（有限 value 否则 fallback），`rangeValue` 夹取到 `[min,max]`；滑块 value 与文本读数统一使用 `rangeValue`。
- `onChange` 仍传 parseInt 字符串，不改变写回配置值语义；仅在展示层规范。

## Risks

- 低：仅展示值计算；测试覆盖 0/缺省/越界，全量门禁与相关 e2e 验证。
