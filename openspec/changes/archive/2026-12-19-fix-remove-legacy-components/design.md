# Design

## Context

`InspectorPresets` 在预设管理迁移后无引用；`common/ContextMenu` 被 `LogViewer` 内联右键菜单取代，只有 `ContextMenu.test.tsx` 导入。删除可消除死代码与“测试绿色但功能不生效”的假覆盖；保留 `common/index.ts` 即使目前无 barrel 消费者，避免无关公共导出变更。

## Decisions

- 直接删除旧组件与其测试，不做 deprecated 壳；仓库非对外 npm 组件库，无兼容性承诺。
- 新增源码契约测试 `legacyComponentGuard.test.ts`：检查文件不存在 + 扫描生产 `.ts/.tsx` 禁止从 `InspectorPresets`/`ContextMenu` 导入（用正则匹配 import from），防止后续误恢复。
- 实际日志右键菜单的 UI 文案契约继续由现有 LogViewer 测试与 e2e 覆盖，不受删除影响。

## Risks

- 低风险：全仓引用扫描确认无生产引用；全量 vitest、tsc、build 与相关 e2e 验证无断链。
