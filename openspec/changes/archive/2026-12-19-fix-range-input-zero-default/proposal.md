# Proposal

## Why

`InputMapper` 的 `range` 控件使用 `value={value || 100}`：

- 当用户把不透明度调到合法的 `0`（RangeInput min 默认 0）时，`0 || 100` 让滑块显示为 100%，与图层实际 0% 不一致；
- 当配置缺值（undefined）时忽略图层 schema 的 `field.value` 默认值（如 ROWTINT/JSON_FIELD_HIGHLIGHT 的 `min=5,max=50,value=20`），滑块错误回退为 100%（还被浏览器夹到 max=50），读数与滑块默认值不一致；
- 配置超出 min/max 时滑块与读数也可能错乱。

先红测试复现：`opacity=0` 滑块值为 100 而非 0；缺省值 20 的滑块值为 50 而非 20。

## What Changes

- `range` case 计算有效值：`value` 为有限数字优先，否则使用有限 `field.value`，再否则 100；并按 `min/max` 夹取；滑块与 `%` 读数共用该有效值。
- 扩展 `InputMapper.test.tsx` 覆盖 0 值、缺省值、越界夹取。

## Capabilities

### Modified Capabilities

- `layer-interaction`：图层配置范围控件忠实展示 0/默认值并夹取越界值。

## Impact

- 前端：`frontend/src/components/DynamicUI/InputMapper.tsx`、`InputMapper.test.tsx`；不改变 onChange 数值与图层语义。
