# Proposal

## Why

中文界面中仍有多处用户可见英文文案：根级错误边界的兜底消息、错误恢复按钮、日志加载态、未知动态字段类型提示、通用按钮加载态，以及右键菜单操作项（Copy/Add Highlight/Add Filter/Add/Remove Bookmark）。在本地化界面中显示英文会造成体验不一致，部分按钮还缺少 `cursor-pointer` 与明确 `type`。

## What Changes

- 将上述用户可见英文文案统一为中文：`未知错误`、`正在加载日志行...`、`未知字段类型：<type>`、`加载中...`、`复制/添加高亮/添加过滤/添加书签/移除书签`。
- 错误边界重试按钮补 `type="button"` 与 `cursor-pointer`；通用 Button 补 `cursor-pointer`。
- 同步更新 `log-viewer-rendering` 空视图状态中旧英文文案描述，新增 `ui-copy-consistency` 规范及组件回归测试。

## Capabilities

### Modified Capabilities

- `log-viewer-rendering`：空视图状态不再引用英文“Loading lines...”，加载态使用中文文案。
- `ui-copy-consistency`（新增）：用户可见错误/加载/未知类型/右键菜单/按钮文案中文化及可交互样式一致性。

## Impact

- 前端：`ErrorBoundary.tsx`、`DynamicUI/InputMapper.tsx`、`LogViewer.tsx`、`common/Button.tsx`、`common/ContextMenu.tsx` 及对应测试。
