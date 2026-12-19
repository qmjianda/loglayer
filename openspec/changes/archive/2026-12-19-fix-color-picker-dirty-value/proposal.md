# Proposal

## Why

颜色配置来自工作区持久化/旧数据，属于外部输入，不能假定一定是合法字符串：

- `ColorPicker` 直接调用 `selectedColor.toUpperCase()` 并作为 `input[type=color]` 的 value，配置为 `null`、对象或空串时会在渲染期抛异常，导致整个配置表单崩溃；
- `InputMapper` 的颜色字段使用 `value || '#3b82f6'`，配置缺值时忽略图层 schema 的 `field.value` 默认色（如 ROWTINT/JSON 高亮的 `#ef4444`），与范围控件此前修复的 `value || 100` 属同源缺陷。

先红测试复现：`selectedColor={null}` 渲染抛 `Cannot read properties of null (reading 'toUpperCase')`；颜色字段缺省且 schema `value='#ef4444'` 时显示 `#3B82F6`。

## What Changes

- `ColorPicker` 在渲染前归一化颜色：仅接受非空字符串，否则回退默认色 `#3b82f6`；色板选中态、系统取色器 value、色块背景统一使用归一化结果。
- `InputMapper` 颜色字段按「有限字符串 value → 有限字符串 `field.value` → `#3b82f6`」选择展示色，非字符串脏值不再进入 `ColorPicker`。
- 扩展 `ColorPicker.test.tsx` 与 `InputMapper.test.tsx` 覆盖脏值与 schema 默认色。

## Capabilities

### Modified Capabilities

- `layer-interaction`：颜色配置控件对脏值与缺省值安全回退，不因持久化数据异常崩溃。

## Impact

- 前端：`frontend/src/components/DynamicUI/ColorPicker.tsx`、`InputMapper.tsx` 及对应测试；不改变颜色写回语义与合法颜色展示。
