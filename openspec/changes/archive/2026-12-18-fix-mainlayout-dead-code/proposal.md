# Proposal

## Why

`frontend/src/components/layouts/MainLayout.tsx` 是从未被任何模块引用的 legacy 组件：

- 全仓库无导入引用（实际应用外壳由 App/SidebarView/EditorArea/InspectorDock 组成）；
- 内含硬编码英文 title `Show Sidebar`，违反中英文案一致要求；
- 其 `showSidebar` prop 被组件内部 `useMainLayout` 状态忽略，保留会误导后续开发。

## What Changes

- 删除 `frontend/src/components/layouts/MainLayout.tsx` 及其空目录。
- 新增静态契约测试 `frontend/src/components/legacyLayoutGuard.test.ts`：扫描 `frontend/src` 源码，禁止出现 `MainLayout.tsx` 或硬编码 `Show Sidebar` 文案（先红后绿）。

## Capabilities

### Modified Capabilities

- `app-shell-controls`：补充“唯一应用外壳布局与无 legacy 死布局组件”契约。

## Impact

- 前端：删除 `frontend/src/components/layouts/MainLayout.tsx`，新增 `frontend/src/components/legacyLayoutGuard.test.ts`。
