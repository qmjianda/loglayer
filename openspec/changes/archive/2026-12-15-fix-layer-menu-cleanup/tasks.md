# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `tests/integration/test_api_endpoints.py`：registry 返回 `is_system_managed`，BOOKMARK 为 true、FILTER 为 false。
- [x] 1.2 `AddLayerMenu.test.tsx`：系统托管 BOOKMARK 不出现在菜单；菜单项带 description 的 title 提示。
- [x] 1.3 `LayersPanel.test.tsx`：JSON_FIELD/TIME_RANGE_FILTER 使用对应图标而非默认图标。
- [x] 1.4 `useLayerManagement.test.ts`：addLayer 拒绝系统托管类型不修改文件图层。先运行确认失败（红）。

## 2. 实现

- [x] 2.1 registry 输出 `is_system_managed`；前端类型补充。
- [x] 2.2 AddLayerMenu 过滤系统层、补图标与 description title；LayersPanel 补图标；useLayerManagement 拒绝系统层并补 BOOKMARK 简称。

## 3. 验证与收尾

- [x] 3.1 目标测试转绿；`python3 -m pytest -q` 与 `npm test` 全绿
- [x] 3.2 `ruff check backend tests tools`、`npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build`
- [x] 3.3 `openspec-cn validate fix-layer-menu-cleanup --strict` 并归档
