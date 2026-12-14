# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `frontend/src/utils/levelFilter.test.ts`：JSON_FIELD/TIME_RANGE_FILTER/RELATIVE_TIME_FILTER 视为过滤层；HIGHLIGHT/ROWTINT/BOOKMARK/FOLDER 与禁用层排除。
- [x] 1.2 `frontend/src/components/FilterBar.test.tsx`：仅 JSON 字段过滤时非空态、展示字段/运算符/值摘要并支持选中/移除；时间范围与相对时间摘要；空配置降级为名称。先运行确认失败（红）。

## 2. 实现

- [x] 2.1 `types.ts` 补齐缺失的 LayerType 枚举值。
- [x] 2.2 `levelFilter.ts` 扩展过滤层白名单。
- [x] 2.3 `FilterBar.tsx` 补图标与 JSON/时间过滤摘要。

## 3. 验证与收尾

- [x] 3.1 目标 vitest 转绿；`npm test` 全量通过
- [x] 3.2 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build`、`ruff check`
- [x] 3.3 `openspec-cn validate fix-filter-bar-layer-coverage --strict` 并归档
