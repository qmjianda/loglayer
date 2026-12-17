# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `useLayerManagement.test.ts`：切文件清空 `selectedLayerId`（含新文件存在同 id 图层的情形）。
- [x] 1.2 `useLayerManagement.test.ts`：选中图层从 layers 消失（删除/撤销/恢复）后 `selectedLayerId` 自动清空。
- [x] 1.3 `InspectorPanel.test.tsx`：已存在等价 JSON_FIELD 图层时点击字段不调用 onAddLayer，改为选中已有层。
- [x] 1.4 `InspectorPanel.test.tsx`：已有层及父分组被禁用时点击字段启用并选中，不新建重复层。
- [x] 1.5 `InspectorPanel.test.tsx`：不同字段仍创建新图层；候选值 equals 已有层同样去重。
- [x] 1.6 运行测试确认失败（红）。

## 2. 实现

- [x] 2.1 `useLayerManagement.ts` 增加 activeFileId 清空与 selectedLayerId 存在性校验 effect。
- [x] 2.2 `InspectorPanel.tsx` 增加 JSON 条件归一化与去重入口，接入字段/高亮/候选值回调。

## 3. 验证

- [x] 3.1 目标 vitest、tsc、lint、format:check、build 全绿。
- [x] 3.2 全量 vitest、pytest、ruff 全绿。
- [x] 3.3 相关 e2e（JSON 日志/检视台）通过。
- [x] 3.4 `openspec-cn validate fix-selection-json-layer-dedupe --strict` 通过并归档。
