# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `frontend/src/utils/layerValidation.test.ts`：过滤/替换/高亮/行背景空值与非法正则、JSON 字段过滤与高亮（字段/值/运算符/正则/数值）、时间范围正则/时间边界格式、相对时间数值/单位、范围图层行号与倒置、等级空选择、未知类型与默认值安全。
- [x] 1.2 `LayersPanel.test.tsx`：非法配置显示警告徽标（含 title 提示），合法配置不显示；`InspectorPanel.test.tsx`：选中非法配置图层显示配置提示面板，合法配置不显示。先确认失败（红）。

## 2. 实现

- [x] 2.1 新增 `utils/layerValidation.ts` 并实现各内置图层校验规则。
- [x] 2.2 `LayersPanel` 渲染警告徽标；`InspectorPanel` 配置区渲染 `role="status"` 提示面板。

## 3. 验证与收尾

- [x] 3.1 目标 vitest 先红后绿；`npm test` 全量通过
- [x] 3.2 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build`、`ruff check backend tests tools`
- [x] 3.3 `openspec-cn validate add-layer-config-validation-feedback --strict` 并归档
