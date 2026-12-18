# Spec Delta

## ADDED Requirements

### Requirement: 废弃 hooks 清理与防回流

前端 `hooks/` 目录 MUST NOT 保留已被替代且无生产引用的旧版 hooks（`useCanvasRender`、`useContextMenu`、`useDrag`、`useFileState`、`useLoadingState`、`useSelection` 及废弃的 `logViewer.ts` 聚簇导出）；`hooks/index.ts` MUST NOT 再导出这些名称；生产源码 MUST NOT 引用这些旧 hook 名称。回归契约测试 SHALL 在任一文件回流或 barrel 恢复导出时失败。

#### Scenario: 废弃 hooks 文件不回流

- **WHEN** 运行 `legacyHooksGuard.test.ts`
- **THEN** `hooks/` 下不存在 `logViewer.ts`、`useCanvasRender.ts`、`useContextMenu.ts`、`useDrag.ts`、`useFileState.ts`、`useLoadingState.ts`、`useSelection.ts`
- **AND** 测试失败提示存在文件

#### Scenario: barrel 与生产代码不引用废弃 hooks

- **WHEN** 检查 `hooks/index.ts` 与所有生产 `.ts/.tsx` 源码
- **THEN** barrel 不包含这些旧 hook 的 `export * from` 导出
- **AND** 生产源码不出现 `useCanvasRender`、`useContextMenu`、`useDrag`、`useFileState`、`useLoadingState`、`useSelection` 引用
