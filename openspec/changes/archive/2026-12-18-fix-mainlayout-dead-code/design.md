# Design

## Context

应用真实布局由 `App.tsx` 编排 `SidebarView`、`EditorArea`（dockview）、`InspectorDock` 与 `StatusBar`。`components/layouts/MainLayout.tsx` 为早期迁移遗留组件，无任何导入方，其中包含固定英文标题 `"Show Sidebar"` 与失效 prop 语义。

## Decisions

- 直接删除该未被引用的文件（及空目录），不修改任何真实布局运行路径，零运行时行为变化。
- 添加源码级契约测试：递归扫描 `frontend/src` 非测试源文件（包含 `.ts/.tsx/.css`），若存在 `MainLayout.tsx` 或包含 `Show Sidebar` 文本则失败；保证清理可追溯并防止死布局/英文文案回流。

## Risks

- 极低风险：已确认无引用；全量 tsc/build/vitest 与相关 E2E 将验证无隐藏动态导入。
