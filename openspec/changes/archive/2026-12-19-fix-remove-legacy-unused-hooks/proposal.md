# Proposal

## Why

前端 `hooks/` 目录保留多份已被替代且无任何生产代码引用的旧版 hook：`useCanvasRender`、`useContextMenu`、`useDrag`、`useFileState`、`useLoadingState`、`useSelection` 以及仅做废弃 hook 二次导出的 `logViewer.ts`。这些模块仍在 `hooks/index.ts` barrel 中导出，形成“看似可用”的入口并携带已知缺陷（如 `useFileState.startWatching` 重复启动不清理旧 `setInterval`、`useDrag` 卸载时不清理 document 监听、`useSelection` 与现 DOM 选择实现重复）。

它们不参与任何测试与运行路径，却增加维护与误用成本，且掩盖了当前选择/拖拽实现的真实所有权。

## What Changes

- 删除无引用的旧版 hook 文件：`hooks/logViewer.ts`、`useCanvasRender.ts`、`useContextMenu.ts`、`useDrag.ts`、`useFileState.ts`、`useLoadingState.ts`、`useSelection.ts`。
- 清理 `hooks/index.ts` 中对应导出与废弃注释。
- 新增 `legacyHooksGuard.test.ts` 源码契约：禁止上述文件回流、禁止 barrel 再导出、禁止生产代码引用这些名称。

## Capabilities

### Modified Capabilities

- `code-quality-gates`：补充废弃 hooks 清理与防回流契约。

## Impact

- 前端：删除 7 个未使用 hook 文件，更新 `frontend/src/hooks/index.ts`，新增 `frontend/src/hooks/legacyHooksGuard.test.ts`。
- 无运行行为改动。
