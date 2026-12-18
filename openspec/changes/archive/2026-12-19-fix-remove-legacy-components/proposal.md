# Proposal

## Why

`frontend/src` 中保留两份已被替代且无生产代码引用的 legacy 组件：

- `components/InspectorPresets.tsx`：右侧检视台旧版预设区，预设入口已迁移到“添加图层”下拉与保存浮层，无任何引用；
- `components/common/ContextMenu.tsx`：旧版 Radix 右键菜单封装，实际日志右键菜单已由 `LogViewer`/`LogViewerOverlays` 内联实现，仅剩一份自测引用。

两者持续增加维护与误用成本，且测试覆盖的是已不挂载的旧实现。先红源码契约测试显示两份文件仍存在。

## What Changes

- 删除 `InspectorPresets.tsx`、`common/ContextMenu.tsx` 及其仅覆盖旧实现的自测 `common/ContextMenu.test.tsx`。
- 新增 `legacyComponentGuard.test.ts` 源码契约：禁止两份 legacy 文件回流、禁止生产源码导入其路径。
- 保持实际使用的 `InspectorPanel`、`LogViewerOverlays` 与 `common/index.ts` 导出不变。

## Capabilities

### Modified Capabilities

- `code-quality-gates`：补充废弃组件清理与防回流契约。

## Impact

- 前端：删除 3 个 legacy 文件，新增 1 个契约测试；无运行时行为变化。
