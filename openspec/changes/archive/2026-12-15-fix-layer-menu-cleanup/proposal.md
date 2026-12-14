# Proposal

## Why

添加图层菜单展示了系统托管的 `BOOKMARK` 图层，点击后会创建一个没有渲染器、无实际书签效果的普通图层，误导用户；同时 `JSON_FIELD`、两个时间过滤层等内置图层在菜单或图层列表缺少对应图标，菜单项也没有描述提示，降低发现效率。

## What Changes

- 注册表 `get_all_types()` 输出 `is_system_managed` 元数据（保留 BOOKMARK 类型用于系统书签与旧数据兼容）。
- `AddLayerMenu` 过滤系统托管图层，菜单项增加 description 的悬停 `title`；`useLayerManagement.addLayer` 防御式拒绝添加系统托管类型。
- 补齐 `AddLayerMenu`/`LayersPanel` 缺失图标（json/clock/history/rowtint/bookmark）与 `BOOKMARK` 简称。
- 补充后端 API 与前端组件/hook 测试。

## Capabilities

### New Capabilities

- `layer-menu-cleanup`: 添加菜单隐藏系统托管图层、补齐内置图层图标与描述提示。

### Modified Capabilities

（无）

## Impact

- 后端：`backend/loglayer/registry.py`
- 前端：`frontend/src/types.ts`、`frontend/src/components/inspector/AddLayerMenu.tsx`、`frontend/src/components/LayersPanel.tsx`、`frontend/src/hooks/useLayerManagement.ts` 及对应测试
- 兼容性：旧预设/工作区中的 BOOKMARK 图层不崩溃，仍可在图层列表删除
