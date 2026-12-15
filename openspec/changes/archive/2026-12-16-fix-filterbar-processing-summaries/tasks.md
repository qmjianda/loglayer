# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `FilterBar.test.tsx`：RANGE 显示 `start ~ end`；TRANSFORM 显示 `find → replace`；缺失配置回退名称。
- [x] 1.2 运行目标测试确认失败（红）。

## 2. 实现

- [x] 2.1 `layerLabel` 增加 RANGE/TRANSFORM 分支。
- [x] 2.2 保持现有 JSON/时间/等级摘要不变。

## 3. 验证与收尾

- [x] 3.1 目标 vitest 先红后绿；全量 `npm test` 通过
- [x] 3.2 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build`
- [x] 3.3 `openspec-cn validate filterbar-processing-summaries --strict` 并归档
