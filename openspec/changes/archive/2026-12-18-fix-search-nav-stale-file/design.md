# Design

## Context

`findNextSearchMatch` / `jumpToRank` 用闭包中的 `activeFileId`/`activePanelId` 发起请求，但 await 后直接 `setCurrentMatch` 并返回 index；期间切换文件/面板或组件卸载后，过期结果仍生效。PR #83 已为书签导航修复同类问题。

## Decisions

- 在 `useSearch` 中通过 ref 跟踪最新 `activeFileId`/`activePanelId`（每次渲染同步）。
- 两个导航函数在入口捕获 `requestFileId`/`requestPanelId`，创建 `isStale()`；每次 `await` 后若 stale 返回 -1（不调用后端后续步骤、不写 store、不返回可跳转索引）。
- 保持正常同文件/同面板导航行为与返回语义不变；`findNextSearchMatch` 的 `nextRank === -1` 保护保留。

## Risks

- 低风险：仅在等待期间切换文件/面板时丢弃过期结果；同文件导航与测试行为不变。
