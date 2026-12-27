# Proposal

## Why

非 Radix 浮层（`BookmarkPopover`、`SavePresetPopover`）此前只在首个输入控件上处理 `Escape`：

- 当键盘焦点移到弹层内的按钮（保存/移除/取消/确认）时，`Escape` 不再关闭弹层，而是冒泡到全局两段式 `Escape` 处理器（清空搜索/收起查找条）或检视台处理器（取消图层选中），产生无关副作用。
- 弹层关闭后焦点留在已被移除的节点上，键盘用户需要重新 Tab 很长的路径才能回到触发按钮。
- `BookmarkPopover` 声明 `role="dialog"` 却缺少 `aria-modal="true"`；`SavePresetPopover` 缺少对话框语义与可访问名称，按钮未显式声明 `type="button"`。

先红证据：新增组件用例在旧代码上 3 条失败（BookmarkPopover 按钮 Escape 未关闭/未拦截全局处理器、缺少 aria-modal；SavePresetPopover 无 `dialog` 角色且按钮 Escape 未关闭/焦点未归还）。

## What Changes

- 新增共享 Hook `frontend/src/hooks/usePopoverDismiss.ts`：在浮层根容器统一处理 `Escape`（`preventDefault` + `stopPropagation` + 调用最新 `onClose`），并在首次渲染时记录触发元素、卸载时归还焦点。
- `BookmarkPopover`：根容器接入共享 Hook，移除 textarea 内重复 `Escape` 逻辑，补齐 `aria-modal="true"`。
- `SavePresetPopover`：根容器接入共享 Hook，补齐 `role="dialog"` / `aria-label="保存预设"`，按钮显式 `type="button"`，输入框只保留 Enter 确认。

## Capabilities

### Modified Capabilities

- `accessible-modal-dialogs`：补充非 Radix 浮层的统一 Escape 关闭、全局处理器隔离、焦点归还与对话框语义要求及场景。

## Impact

- 前端：`frontend/src/hooks/usePopoverDismiss.ts`、`frontend/src/components/BookmarkPopover.tsx`、`frontend/src/components/inspector/SavePresetPopover.tsx` 及对应组件测试。
- 无 Rust/协议/版本号/依赖变更。
