# Proposal

## Why

`useSearch` 对 `searchQuery` 做 250ms 防抖，但防抖状态在切换激活面板时不重置：

- 从面板 A 切到面板 B 的瞬间，`debouncedQuery` 仍是 A 的查询；effect 以 `debouncedQuery !== lastQueryByPanelRef[B]` 判定为“新搜索”，立即把 B 的 `currentMatchRank/currentMatchIndex` 重置为 -1、`isSearching` 置 true，并清除显示匹配数；
- B 的防抖值到达后再次被视为新搜索，导致切回面板无法恢复原导航位置，且可能向 B 发出旧面板查询的中间态调度。

先红测试复现：面板 p2（query=beta，rank=1/index=20）切到 p1 再切回 p2 后 rank 变为 -1；`useDebouncedValue` 传入 resetKey 切换时仍返回上一面板的防抖值。

## What Changes

- `useDebouncedValue` 增加可选 `resetKey`：key 变化时立即采用新值且不沿用旧上下文的防抖状态；同 key 下保持原 250ms 防抖行为。
- `useSearch` 以 `activePanelId` 作为 resetKey，切 tab 时立即以目标面板的当前查询驱动同步，保持 per-tab 当前匹配位置与 `isSearching` 状态。
- 新增回归测试覆盖 `useDebouncedValue` resetKey 与 `useSearch` 切换面板保留 rank/同步正确查询。

## Capabilities

### Modified Capabilities

- `per-tab-search`：面板切换时防抖上下文隔离并保留目标面板当前匹配位置。

## Impact

- 前端：`frontend/src/hooks/useDebouncedValue.ts`、`frontend/src/hooks/useSearch.ts` 及对应测试；不改变同面板输入防抖延迟与搜索语义。
