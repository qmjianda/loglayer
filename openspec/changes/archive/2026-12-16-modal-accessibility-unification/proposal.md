# Proposal

## Why

应用级模态面板（设置、键盘快捷键、命令面板、诊断浮层）目前手写全屏遮罩与窗口 `Escape` 监听：`SettingsPanel` 与 `KeyboardShortcutsPanel` 没有 `role="dialog"` / `aria-modal` / 焦点陷阱和焦点归还，`DebugOverlay` 没有对话框语义与 Escape 关闭，`CommandPalette` 虽有 `role="dialog"` 但无模态语义与焦点约束。需要复用已安装的 `@radix-ui/react-dialog` 统一可访问性与关闭行为。

## What Changes

- 将 `SettingsPanel`、`KeyboardShortcutsPanel`、`CommandPalette`、`DebugOverlay` 迁移到 Radix Dialog（Portal / Overlay / Content / Title / Description / Close）。
- 为每个面板提供可访问名称与描述，打开时将焦点移入面板（快捷键与命令面板直接聚焦搜索输入框），保持原样式与 `data-testid`。
- 统一由 Radix 处理 `Escape`、遮罩点击、焦点陷阱与关闭后的焦点归还，移除手写 `window` 键监听与遮罩点击逻辑。
- 新增模态可访问性验收测试，覆盖四个面板的角色、名称、初始焦点与关闭行为。

## Capabilities

### New Capabilities

- `accessible-modal-dialogs`: 应用级模态面板的对话框语义、焦点管理、键盘与遮罩关闭契约。

### Modified Capabilities

（无）

## Impact

- 前端组件：`frontend/src/components/SettingsPanel.tsx`、`KeyboardShortcutsPanel.tsx`、`CommandPalette.tsx`、`DebugOverlay.tsx`
- 测试：新增模态可访问性测试，既有面板相关测试保持通过
- 复用既有依赖 `@radix-ui/react-dialog`，无新增依赖；无后端/API 变更
- 不包含 `RemotePathPicker` 与 `BookmarkPopover`（后续单独评估）
