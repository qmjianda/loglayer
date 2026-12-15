# Proposal

## Why

顶部过滤条用静态枚举 `isFilteringLayer` 判断哪些图层属于当前过滤条件。插件系统允许注册 `filtering` / `transform` 类图层，但插件图层即使已启用也不会出现在过滤条中，用户无法从顶部看到当前过滤条件或快速移除，只能回到图层面板操作，与内置图层体验不一致。

## What Changes

- `LayerRegistryEntry` 增加后端已返回的 `category` 字段类型。
- `isFilteringLayer(layer, registry?)` 在静态内置列表之外按 registry 的 `category` 识别 `filtering` / `transform` 插件图层；未知类型安全回退。
- `useLayerManagement` 暴露 registry；`App` 将其传给 `FilterBar`，避免新增重复请求。
- 移除 `useLayerRegistry` 每次加载都打印完整 registry JSON 的裸 `console.log`（调试日志规范）。
- 新增 `levelFilter` 与 `FilterBar` 测试：插件过滤/转换图层显示并可移除、无 registry 时保持旧行为、渲染类插件不显示。

## Capabilities

### New Capabilities

- `filterbar-layer-coverage`: 过滤条对内置与插件过滤/转换图层的覆盖与回退。

### Modified Capabilities

（无）

## Impact

- 前端：`frontend/src/types.ts`、`frontend/src/utils/levelFilter.ts`、`frontend/src/components/FilterBar.tsx`、`frontend/src/App.tsx`、`frontend/src/hooks/useLayerManagement.ts`、`frontend/src/hooks/useLayerRegistry.ts`
- 测试：`frontend/src/components/FilterBar.test.tsx`、`frontend/src/utils/levelFilter.test.ts`
