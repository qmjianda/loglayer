# Proposal

## Why

多个可调整尺寸组件在 `mousedown` 上手动向 `document`/`window` 添加 `mousemove`/`mouseup` 监听，仅在 `mouseup` 中移除：若拖拽过程中组件卸载（关闭面板/标签页、切换布局等），监听器不会被清理，持续持有闭包并可能触发已卸载组件的 `setState`，属于资源泄漏。

涉及：
- `SidebarView` 侧栏宽度拖拽（document）
- `InspectorDock` 检视台宽度拖拽（document）
- `InspectorPanel` 配置区高度拖拽（document）
- `EditorFindWidget` 查找条宽度拖拽（window）

## What Changes

- 新增共享 hook `useGlobalDrag`：统一管理 `mousemove`/`mouseup` 会话，`mouseup` 或重复开始时清理上一会话，组件卸载时通过 effect cleanup 自动移除在途监听。
- 上述 4 个组件改用 `useGlobalDrag` 的 `startDrag`，去除重复手写监听清理。
- 新增 hook 单测与 4 个组件卸载清理回归测试，同步 OpenSpec `ui-drag-lifecycle`。

## Capabilities

### Modified Capabilities

- `ui-drag-lifecycle`（新增）：全局拖拽监听会话生命周期与卸载清理契约。

## Impact

- 前端：新增 `frontend/src/hooks/useGlobalDrag.ts`；修改 `SidebarView.tsx`、`InspectorDock.tsx`、`InspectorPanel.tsx`、`EditorFindWidget.tsx` 及对应测试。
