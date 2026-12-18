# Proposal

## Why

左侧栏 `UnifiedPanel` 的主要导航控件不可键盘操作：

- “资源管理器 / 最近文件 / 历史文件”三个折叠分区标题是仅绑定 `onClick` 的 `div`，无 `role="button"`、`tabIndex`、`aria-expanded` 与 Enter/Space 处理，键盘用户无法折叠/展开；
- 最近文件行与历史文件行同样是仅 `onClick` 的 `div`，无焦点与键盘激活，无法用 Tab/Enter/Space 打开；
- 最近/历史移除按钮缺少显式按钮类型（历史删除）与可访问名称（依赖 title）；
- “浏览并打开 (Open)”残留英文后缀，与中文界面文案规范不一致。

先红测试 4 例失败：分区标题无法按 button 角色定位、列表行无 tabIndex/键盘响应、浏览并打开按钮名称含 `(Open)`。

## What Changes

- 三个分区标题改为可聚焦按钮语义（`role="button"`、`tabIndex={0}`、`aria-expanded`），支持 Enter/Space 切换，嵌套清空按钮不冒泡触发折叠。
- 最近/历史文件行增加 `role="button"`、`tabIndex={0}` 与 Enter/Space 激活；嵌套移除按钮的键盘/点击不触发打开。
- 移除按钮补充 `type="button"` 与显式 `aria-label`；装饰性 SVG 加 `aria-hidden`。
- “浏览并打开 (Open)”改为“浏览并打开”，同时补充 `type="button"`。

## Capabilities

### Modified Capabilities

- `file-tree-navigation`：补充侧栏分区与最近/历史文件项的键盘可操作、ARIA 状态与按钮文案契约。

## Impact

- 前端：`frontend/src/components/UnifiedPanel.tsx`、新增 `UnifiedPanel.test.tsx`；不改变布局与鼠标交互行为。
