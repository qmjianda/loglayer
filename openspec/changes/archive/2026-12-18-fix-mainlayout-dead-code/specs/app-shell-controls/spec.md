# Spec Delta

## ADDED Requirements

### Requirement: 清理未使用 legacy MainLayout 组件与英文标题

应用外壳 SHALL 仅由实际挂载的 App 布局组件（SidebarView/EditorArea/InspectorDock/StatusBar）承担；源码 MUST NOT 保留未被引用的 `components/layouts/MainLayout.tsx` 死组件，也 MUST NOT 存在硬编码英文 `Show Sidebar` 标题。仓库 SHALL 提供源码契约测试扫描并防止此类 legacy 布局组件/文案回流。

#### Scenario: 源码契约扫描

- **WHEN** 运行前端源码契约测试扫描 `frontend/src` 非测试源文件
- **THEN** 不存在名为 `MainLayout.tsx` 的文件
- **AND** 不存在包含 `Show Sidebar` 文本的源文件

#### Scenario: 应用外壳功能不变

- **WHEN** 执行前端类型检查、构建与相关 E2E
- **THEN** 布局渲染与侧栏/侧栏折叠等既有行为保持正常
