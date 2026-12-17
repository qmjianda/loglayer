# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `InspectorPanel.test.tsx`：图层区展开箭头为 `rotate-90`、折叠后不为 `rotate-90`；书签区默认折叠无 `rotate-90`、点击后为 `rotate-90`。
- [x] 1.2 `InspectorPanel.test.tsx`：重命名输入框按 Escape 取消编辑且不调用 `setSelectedLayerId(null)`。
- [x] 1.3 `InspectorPanel.test.tsx`：保存预设浮层输入框按 Escape 关闭浮层且不调用 `setSelectedLayerId(null)`。
- [x] 1.4 `InspectorPanel.test.tsx`：配置表单输入框内按 Escape 不取消选中；配置区非输入态按 Escape 仍取消选中。
- [x] 1.5 运行新增测试确认失败（红）。

## 2. 实现

- [x] 2.1 修正 `InspectorPanel.tsx` 通用 SectionHeader 与书签区折叠箭头旋转条件。
- [x] 2.2 `LayersPanel.tsx` 重命名 Escape 与 `SavePresetPopover.tsx` 预设 Escape 显式阻止冒泡/默认行为。
- [x] 2.3 `InspectorPanel.tsx` 根节点 Escape 忽略 `defaultPrevented` 与输入控件/contenteditable 来源。

## 3. 验证

- [x] 3.1 目标 vitest、tsc、lint、format:check、build 全绿。
- [x] 3.2 `python3 -m pytest -q`、`ruff check backend tests tools` 全绿。
- [x] 3.3 相关 e2e（`test_right_inspector_panel.py` 等）通过。
- [x] 3.4 `openspec-cn validate fix-inspector-interaction-guards --strict` 通过并归档。
