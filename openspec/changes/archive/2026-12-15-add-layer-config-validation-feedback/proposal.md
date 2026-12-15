# Proposal

## Why

多个图层在配置非法或不完整时会静默 no-op：非法正则的 HIGHLIGHT/ROWTINT 无任何高亮、JSON 字段过滤缺少字段或值不生效、时间范围边界格式错误被忽略、RANGE 起点大于终点直接过滤为空、LEVEL 未选等级会隐藏全部日志。用户看不到原因，容易误以为功能故障。

## What Changes

- 新增前端 `utils/layerValidation.ts`：`getLayerConfigIssues(type, config)` 集中校验内置图层配置，返回可读提示（正则无效、未填必填项、数值/时间格式非法、行号倒置、未选日志等级等）。
- `LayersPanel` 图层行在配置有问题时展示琥珀色警告图标（带 `title`/`aria-label` 列出全部提示，不阻塞操作）。
- `InspectorPanel` 选中图层配置区展示配置提示面板（`role="status"`，逐条列出问题），随配置实时更新；表单本身不变。
- 补充校验规则单测、组件测试与 OpenSpec 规范；不改变后端执行语义。

## Capabilities

### New Capabilities

- `layer-config-validation-feedback`: 图层配置问题的前端校验规则、图层行警告徽标与配置表单提示。

### Modified Capabilities

（无）

## Impact

- 前端：`frontend/src/utils/layerValidation.ts`（新增）、`components/LayersPanel.tsx`、`components/InspectorPanel.tsx` 及对应测试
- 无后端/持久化/依赖变更
