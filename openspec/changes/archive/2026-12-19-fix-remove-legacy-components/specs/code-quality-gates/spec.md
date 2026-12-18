# Spec Delta

## ADDED Requirements

### Requirement: 废弃组件清理与防回流

前端源码 MUST NOT 保留已无生产引用的 legacy 组件 `components/InspectorPresets.tsx` 与 `components/common/ContextMenu.tsx`；生产 `.ts/.tsx` 源码 MUST NOT 从这两个模块路径导入。回归契约测试 SHALL 在任一文件回流或生产代码恢复导入时失败。

#### Scenario: 废弃组件文件不回流

- **WHEN** 运行 `legacyComponentGuard.test.ts`
- **THEN** `frontend/src/components/InspectorPresets.tsx` 与 `frontend/src/components/common/ContextMenu.tsx` 均不存在
- **AND** 任一文件存在时断言失败并列出路径

#### Scenario: 生产代码不导入废弃组件

- **WHEN** 扫描所有生产 `.ts/.tsx` 源码的 import 语句
- **THEN** 不存在从 `InspectorPresets` 或 `ContextMenu` 模块导入的路径
