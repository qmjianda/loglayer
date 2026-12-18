# Design

## Context

浏览器原生 `<button>` 的键盘激活（Enter/Space）派发 `click` 事件；仅在 `onMouseDown` 上执行业务逻辑会让鼠标可用而键盘完全失效，且默认 `type="submit"` 在未来处于表单内时有误提交风险。

## Decisions

- `AddLayerMenu` 菜单项改为 `type="button"` + `onClick`；外部点击关闭仍由 `document` 的 `mousedown` 监听处理，点击菜单内部时 `menuRef.current.contains(target)` 为真不会误关。
- 挂载 effect 使用 `menuRef.current?.querySelector('button')?.focus()` 将焦点移入首个菜单项，满足键盘打开后可立即用 Enter/Tab 操作。
- 捕获阶段监听 Escape：`preventDefault()` + `stopPropagation()` 关闭菜单，避免同一次 Esc 继续触发全局“清空搜索/收起查找条”。
- `InspectorPanel` 触发按钮保留 `onMouseDown` 的 `stopPropagation()`（避免打开状态下再次点击触发按钮时文档级外部点击监听先把菜单关掉），业务切换移到 `onClick`；`新建分组`按钮直接 `type="button"` + `onClick`。
- 既有外部点击关闭语义（`mousedown`）保持不变。

## Risks

- 低风险：仅改变按钮激活事件来源与菜单键盘行为；鼠标点击仍触发 click，既有调用回调语义与测试已更新覆盖。
