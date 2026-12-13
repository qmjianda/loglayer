# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `frontend/src/rendering/layerPlan.test.ts`：启用/禁用/文件夹级联过滤、空计划稳定、签名稳定。
- [x] 1.2 新增 `frontend/src/rendering/matcherCache.test.ts`：相同配置复用正则、不同配置不复用、`renderLayers` 使用预计算签名。
- [x] 1.3 新增 `frontend/src/components/LogViewer.layerPlan.test.tsx`：mock `buildLayerPlan`，100 行只构建一次。
- [x] 1.4 运行测试确认失败（红，模块/导出不存在）。

## 2. 实现

- [x] 2.1 新增 `rendering/layerPlan.ts`：`LayerPlan`、`EMPTY_LAYER_PLAN`、`buildLayerPlan`。
- [x] 2.2 `registry.ts`：导出 `buildMatcher` 并加有界正则缓存；`renderLayers` 接受可选签名。
- [x] 2.3 `LogViewer` 用 `useMemo` 构建计划并下传；`LogRow` 改收 `layerPlan`。
- [x] 2.4 运行新增测试转绿；现有渲染/滚动测试保绿（51 passed）。

## 3. 验证

- [x] 3.1 新增 7 例通过
- [x] 3.2 `npx tsc --noEmit`
- [x] 3.3 `npm run lint` / `npm run format:check`
- [x] 3.4 `npm test` 全绿（73 files / 381 tests，129.84s）
- [x] 3.5 `npm run e2e` 58 passed（231.59s）

## 4. 收尾

- [x] 4.1 `openspec-cn validate log-viewer-layer-plan --strict`
- [x] 4.2 归档变更
