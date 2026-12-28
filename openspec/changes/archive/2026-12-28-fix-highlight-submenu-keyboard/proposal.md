# Proposal

## Why

- 日志右键菜单中的“高亮”色板子菜单已具备 `role="menu"`/`menuitem` 语义与 Tab/方向键可达，但缺少子菜单层次化键盘开合：触发项按 `ArrowRight`/`Enter`/`Space` 展开后焦点仍留在触发项，子菜单内按 `ArrowLeft` 无法返回触发项。
- 子菜单展开时按 `Escape` 会被父级 `LogViewer` 的 document 捕获监听直接关闭整棵右键菜单并归还焦点到菜单外，无法按层收起子菜单。
- 键盘/读屏用户需要依赖 Tab 逐个穿越色块，不符合 WAI-ARIA 子菜单交互惯例。

## What Changes

- `HighlightColorMenu` 触发项支持 `ArrowRight`/`Enter`/`Space` 展开子菜单并聚焦首个色块，`ArrowLeft`/再次激活仅收起子菜单并归还触发项焦点；鼠标点击与 hover 展开保持原语义（不抢焦点）。
- `HighlightColorMenu` 子菜单内 `ArrowLeft`/`Escape` 仅收起子菜单并把焦点归还触发项；子菜单展开期间在 `window` 捕获阶段消费 `Escape`，阻止父级 `document` 捕获监听误关整棵右键菜单；子菜单收起后 `Escape` 继续关闭整棵菜单。
- 先红后绿：组件单测、右键菜单集成测试与真实浏览器 E2E 看护（含 `aria-expanded` 与焦点归属）。

## Capabilities

### New Requirements

- `log-overlays`：新增「高亮色板子菜单支持层次化键盘开合与逐层关闭」Requirement（3 场景）。

## Impact

- 仅 `frontend/src/components/logViewer/HighlightColorMenu.tsx`、对应单测与 `tests/e2e/test_analysis_workflow.py`；协议/后端/README/HelpPanel/版本号/依赖无变化。
