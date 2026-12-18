# Proposal

## Why

“添加图层”下拉菜单与右侧操作台工具栏的键盘可操作性缺失：

- `AddLayerMenu` 的内置图层、插件图层、预设应用与删除按钮全部只绑定 `onMouseDown`，按钮也未声明 `type="button"`。键盘 Enter/Space 激活按钮时浏览器只派发 `click`，因此键盘用户无法选择任何菜单项；
- `InspectorPanel` 的“添加图层”触发按钮与“新建分组”按钮同样只监听 `onMouseDown`，键盘无法打开菜单或新增分组；
- 菜单打开后不移动焦点，且按 Escape 无法关闭菜单（可能误触全局 Escape 清空搜索）。

## What Changes

- `AddLayerMenu` 所有菜单项按钮改为 `type="button"` + `onClick`，保留点击回调关闭/应用语义；挂载时聚焦首个菜单项；监听捕获阶段 Escape 关闭菜单并 `preventDefault`/`stopPropagation`。
- `InspectorPanel` 的“添加图层”触发按钮改为 `type="button"` + `onClick`（保留 `onMouseDown` 阻止外部点击监听抢先关闭），`新建分组`按钮改为 `type="button"` + `onClick`。
- 更新组件测试：新增 click 激活、按钮类型、首个菜单项聚焦、Escape 关闭与阻止冒泡、工具栏 click 激活断言；既有点击测试从 `mouseDown` 同步为 `click`（外部点击关闭仍为 `mousedown`）。

## Capabilities

### Modified Capabilities

- `right-inspector-panel`：补充添加图层下拉与工具栏按钮的键盘可操作契约。

## Impact

- 前端：`frontend/src/components/inspector/AddLayerMenu.tsx`、`frontend/src/components/InspectorPanel.tsx` 及对应测试。
