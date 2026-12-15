# Proposal

## Why

应用预设（`applyPreset`）不检查 registry：旧版本预设中的已删除/未知图层类型，或系统托管 BOOKMARK，会被直接加入当前文件。未知类型在 UI 中显示为死图层（后端无法实例化、过滤/渲染均无效），用户难以发现并清理；系统托管层也不应通过预设恢复。

## What Changes

- registry 已加载（非空）时，`applyPreset` 跳过未知类型与 `is_system_managed` 图层；FOLDER 始终允许。
- registry 未加载时保持原行为，避免启动早期误跳过。
- 新增测试：未知类型/系统层被跳过，内置 HIGHLIGHT 与 FOLDER 正常应用；registry 为空时兼容旧行为。

## Capabilities

### New Capabilities

- `preset-layer-compatibility`: 预设应用时的图层类型/系统层兼容性过滤。

### Modified Capabilities

（无）

## Impact

- 前端：`frontend/src/hooks/useLayerManagement.ts`、`frontend/src/hooks/useLayerManagement.test.ts`
