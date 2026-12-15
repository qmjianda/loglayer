# Proposal

## Why

`TIME_RANGE` 的 `format` 是 Python `strptime` 格式串。用户写成 `%Q` 等未知指令时，后端 `TimeRangeMatcher` 解析边界失败后保持“无边界”，图层静默不过滤任何行；前端现有校验只检查 pattern，不检查 format，用户看不到原因。

## What Changes

- 前端 `getLayerConfigIssues` 增加 `TIME_RANGE.format` 校验：
  - 显式为空 → “未填写时间格式”；
  - 含未知 `%` 指令或末尾孤立 `%` → “时间格式无效”；
  - 支持 Python strptime 常用指令与 `%%`。
- 已知合法格式（默认 `%Y-%m-%d %H:%M:%S`、带毫秒/时区等）不误报。
- 新增单测覆盖合法/非法指令、空格式与末尾 `%`。

## Capabilities

### New Capabilities

- `time-format-validation`: 自定义时间图层 `format` 的前端格式校验。

### Modified Capabilities

（无）

## Impact

- 前端：`frontend/src/utils/layerValidation.ts`、`frontend/src/utils/layerValidation.test.ts`
