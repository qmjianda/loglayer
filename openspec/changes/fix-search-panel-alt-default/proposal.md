# Proposal

## Why

`find-widget-shortcuts` 规范明确要求：侧栏 `SearchPanel` 与编辑器查找条聚焦时，`Alt+C`/`Alt+W`/`Alt+R` 分别切换大小写/全字/正则并阻止默认行为；未定义的 `Alt+X` 等组合 MUST NOT 切换搜索选项，也 MUST NOT 阻止默认行为（保证 macOS Option 输入特殊字符等）。

原生 `SearchPanel.handleKeyDown` 在 `if (e.altKey)` 入口即调用 `e.preventDefault()`，随后才判断快捷键；因此任何 Alt 组合（如 `Alt+X`、`Alt+E`）都会吞掉浏览器/输入法默认行为；`EditorFindWidget` 已按规范仅在命中的分支内 `preventDefault`，两处不一致。

先红：`SearchPanel.test.tsx` 新增「未定义的 Alt 组合不切换选项且不阻止默认行为」；初始 `fireEvent.keyDown(input, { key:'x', code:'KeyX', altKey:true })` 返回 `false`（默认行为被阻止，期望 `true` 且 `setConfig` 未调用）。

## What Changes

- 将 `e.preventDefault()` 移入 `KeyC`/`KeyW`/`KeyR` 三个命中分支内，与 `EditorFindWidget` 一致；未定义 Alt 组合不调用 `setConfig` 也不阻止默认行为。
- 新增前端测试覆盖未定义 Alt 组合；既有 Alt+C/W/R 切换与阻止默认测试保持通过。

## Capabilities

### Modified Capabilities

- `find-widget-shortcuts`：侧栏搜索框仅对已定义的 Alt+C/W/R 阻止默认行为，其他 Alt 组合不拦截。

## Impact

- 前端：`frontend/src/components/SearchPanel.tsx`、`frontend/src/components/SearchPanel.test.tsx`
- 无协议/Rust 变化、不改版本号。
