# Proposal

## Why

复制路径与保存预设的短暂成功状态用裸 `setTimeout` 延迟清除：

- 连续触发时旧定时器未取消，会提前清除新的成功状态（例如 0.8s 内连续复制，第一次定时器在 1.5s 时把第二次的成功提示清掉）；
- 组件卸载后定时器仍触发 `setState`，存在状态更新泄漏/警告。

## What Changes

- `InspectorFileHeader` 复制成功状态定时器使用 ref 保存，重触发前清理旧定时器，卸载时清理。
- `useLayerManagement` 预设保存 `saveStatus` 定时器同样保存 ref、重触发前清理、卸载时清理。
- 补两处延迟反馈定时器的确定性回归测试（fake timers）。

## Capabilities

### Modified Capabilities

- `ui-feedback-state`（新增）：短时成功反馈状态定时器清理与重触发语义。

## Impact

- 前端：`frontend/src/components/InspectorFileHeader.tsx`、`frontend/src/hooks/useLayerManagement.ts` 及对应测试。
