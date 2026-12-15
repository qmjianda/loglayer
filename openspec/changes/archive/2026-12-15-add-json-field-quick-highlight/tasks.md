# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `InspectorJsonFields.test.tsx`：提供 `onHighlightField` 时点击高亮按钮回调路径且不触发过滤回调；未提供时不渲染高亮按钮。
- [x] 1.2 `InspectorPanel.test.tsx`：点击字段高亮按钮调用 `onAddLayer(LayerType.JSON_FIELD_HIGHLIGHT, { field, operator: 'exists' })`，原过滤入口保持生成 JSON_FIELD。先确认失败（红）。

## 2. 实现

- [x] 2.1 `InspectorJsonFields` 增加高亮按钮与可选 `onHighlightField` prop。
- [x] 2.2 `InspectorPanel` 传入高亮回调生成预填 JSON_FIELD_HIGHLIGHT 图层。

## 3. 验证与收尾

- [x] 3.1 目标 vitest 转绿；`npm test` 全量通过
- [x] 3.2 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build`、`ruff check backend tests tools`
- [x] 3.3 `openspec-cn validate add-json-field-quick-highlight --strict` 并归档
