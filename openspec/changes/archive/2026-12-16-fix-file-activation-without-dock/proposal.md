# Proposal

## Why

`openFileInEditor` 在 dockview API 尚未就绪时直接 return，连 `handleFileActivate` 都不调用。工作区搜索/最近文件等入口若在 dock 就绪前触发，会出现文件面板/后端会话未打开（E2E 偶发：点击工作区搜索结果后文件仍 closed）。文件激活不应依赖 UI dock 是否已挂载。

## What Changes

- `openFileInEditor` 先执行 `handleFileActivate(fileId)`，再检查 dock API；API 不可用时仅跳过面板创建，不阻断后端加载与激活状态。
- API 可用时行为不变（激活已有面板或 addPanel），不重复调用 activate。
- 新增测试：dock=null 仍激活；dock 可用时 addPanel + 激活一次。

## Capabilities

### New Capabilities

- `file-activation-resilience`: 文件激活与 dockview 就绪解耦。

### Modified Capabilities

（无）

## Impact

- 前端：`frontend/src/hooks/useFileActions.ts`、`frontend/src/hooks/useFileActions.test.ts`
