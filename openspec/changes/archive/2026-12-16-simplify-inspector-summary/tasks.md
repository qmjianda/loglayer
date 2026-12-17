# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `LayersPanel.interaction.test.tsx`：再次点击已选中图层/Enter 不调用 `onSelect(null)`；未选中点击仍选中；空白区域点击取消选中。
- [x] 1.2 `InspectorPanel.test.tsx`：未选中图层渲染空态（无 `summary-stats`/旧摘要）；选中图层渲染配置；Escape 与关闭按钮取消选中；保留 `improve-json-filter-ux` 的高度/警告测试。
- [x] 1.3 新增 `InspectorFileHeader.test.tsx`：展示文件名与路径、复制路径；不包含级别统计元素。
- [x] 1.4 `levelFilter.test.ts`：移除 `toggleQuickLevel` 测试，保留 `getQuickLevels` 行为。
- [x] 1.5 `App` 打开/加载文件不再请求 `getLogLevelStats`（通过删除 hook 测试覆盖并静态校验无调用）。
- [x] 1.6 更新 `tests/e2e/test_analysis_workflow.py` 中依赖摘要级别按钮的用例，改为验证不自动拉取/通过图层添加入口或移除该过时用例并说明。
- [x] 1.7 运行新增/修改测试确认失败（红）。

## 2. 实现

- [x] 2.1 新增 `InspectorFileHeader`（文件名 + 路径 + 复制反馈），删除 `InspectorSummary.tsx` 与 `InspectorSummary.test.tsx`。
- [x] 2.2 `InspectorPanel`：替换未选中分支为空态；移除级别统计 props；接入文件栏；保留高度/分隔条/JSON 警告；支持 Escape 取消选中。
- [x] 2.3 `LayersPanel`：再次点击已选中图层不再取消选中（鼠标与键盘）。
- [x] 2.4 `InspectorDock` 移除级别统计 props 与透传。
- [x] 2.5 `App` 移除 `useLogLevelStats`、自动拉取、`activeLevels`、`handleToggleLevel`；删除 `useLogLevelStats.ts` 与测试。
- [x] 2.6 `levelFilter.ts` 移除 `toggleQuickLevel` 及测试；保留历史 `quick-level-filter` 图层标签能力。
- [x] 2.7 同步 InspectorPanel/InspectorDock 等测试中的 props 与断言。

## 3. 验证

- [x] 3.1 `npm test`、`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build` 全绿。
- [x] 3.2 `python3 -m pytest -q`、`ruff check backend tests` 全绿。
- [x] 3.3 相关 e2e（若环境允许）或说明限制。
- [x] 3.4 `openspec-cn validate simplify-inspector-summary --strict` 通过。
