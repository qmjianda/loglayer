# Proposal

## Why

`LogViewer.tsx` 仍约 1250 行，同时负责滚动几何/缩放、滚动位置持久化、行窗口、按需拉取、右键菜单/评论/JSON 浮层、键盘与 ruler。几何与滚动逻辑夹在数据拉取之间，改动滚动行为需要跨越大量无关代码；滚动位置存储与浮层 JSX 也无法独立测试。

## What Changes

- 新增 `utils/scrollMemory.ts`：有界 LRU 滚动位置存储（`rememberScrollPosition` / `readScrollPosition` / `clearScrollMemory`）。
- 新增 `utils/viewerGeometry.ts`：纯函数计算缩放几何（30M px 上限）与渲染窗口。
- 新增 `hooks/useViewerGeometry.ts`：拥有容器测量、`scrollTop/viewportHeight` 状态、原生 scroll/wheel 监听与窗口滑动；删除未使用的 `viewportWidth` 状态。
- 新增 `components/logViewer/LogViewerOverlays.tsx`：右键菜单、书签评论、JSON 展开三个 portal 浮层。
- `LogViewer` 只保留 props、数据拉取/监听状态与 JSX 编排。

## Capabilities

### New Capabilities

- `log-viewer-decomposition`: 滚动记忆、缩放几何、渲染窗口与浮层组件的行为契约。

### Modified Capabilities

（无）

## Impact

- `frontend/src/utils/scrollMemory.ts`、`utils/viewerGeometry.ts`、`hooks/useViewerGeometry.ts`、`components/logViewer/LogViewerOverlays.tsx`（新增）
- `frontend/src/components/LogViewer.tsx`
- 新增对应单测；现有 `LogViewer.*.test.tsx`、`split_preserve_scroll` e2e 回归
