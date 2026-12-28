# Proposal

## Why

- `JsonTreeView` 的每个 `role="treeitem"` 容器都绑定 `onKeyDown`，且子节点 DOM 嵌套在父节点自身内部；未校验事件来源是否为当前节点，导致在嵌套节点按 Enter/Space/方向键时事件冒泡，祖先节点也被同时折叠/展开，键盘操作会破坏整棵树状态（可访问性阻断）。
- `RemotePathPicker` 的目录加载只有请求序号（防并发乱序），但关闭或卸载时未使在途请求失效；用户取消/关闭后才返回的目录响应仍会写入组件状态并覆盖 `localStorage` 上次路径记忆，导致下一次打开跳回被取消的目录。

## What Changes

- `frontend/src/utils/keyboard.ts` 抽出共享 `isSelfTargetedEvent`（`target === currentTarget`），`handleActivationKey` 复用；`JsonTreeView` 键盘处理器接入，只响应当前聚焦节点自身按键。
- `RemotePathPicker` 打开 effect 增加清理：关闭/卸载/依赖变化时递增 `loadRequestRef` 使在途目录请求失效，关闭时复位加载/错误状态；迟到响应不再写状态或 `lastPath` 记忆。
- 新增先红后绿组件测试与共享键盘工具单测。

## Capabilities

### Modified Capabilities

- `log-overlays`：新增「JSON 树嵌套节点键盘事件不冒泡影响祖先」Requirement。
- `remote-picker-keyboard`：新增「路径选择器关闭或卸载后在途目录响应失效」Requirement。

## Impact

- 仅 `frontend/src/components/JsonTreeView.tsx`、`RemotePathPicker.tsx`、`utils/keyboard.ts` 及测试；协议/后端/README/HelpPanel/版本号/依赖无变化。
