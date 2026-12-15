# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `levelFilter.test.ts`：registry 中 `category=filtering|transform` 的插件类型视为过滤条件，`rendering`/未知类型不显示；禁用时不显示。
- [x] 1.2 `FilterBar.test.tsx`：传入 registry 时插件过滤/转换图层渲染摘要并可选中/移除；不传 registry 时插件图层不显示（旧行为）；内置图层不受影响。
- [x] 1.3 运行目标测试确认失败（红）。

## 2. 实现

- [x] 2.1 `LayerRegistryEntry` 增加 `category?: string`。
- [x] 2.2 `isFilteringLayer` 接受可选 registry 并按 category 回退；`FilterBar` 增加可选 `registry` prop。
- [x] 2.3 `useLayerManagement` 返回 registry；`App` 传入 FilterBar。
- [x] 2.4 移除 `useLayerRegistry` 的裸 console.log。

## 3. 验证与收尾

- [x] 3.1 目标 vitest 先红后绿；全量 `npm test` 通过
- [x] 3.2 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build`
- [x] 3.3 `openspec-cn validate fix-filterbar-plugin-layers --strict` 并归档，主规范纳入同一 PR
