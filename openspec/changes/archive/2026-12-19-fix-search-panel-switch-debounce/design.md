# Design

## Context

`useDebouncedValue(value, delayMs)` 只保存一个防抖值，`useSearch` 在 `activePanelId` 变化导致 effect 重跑时仍读取旧面板的防抖查询，与 per-tab 状态读取（`tab = tabs[activePanelId]` 已切换为目标面板）错位，触发 `isNewSearch` 误判并重置目标面板导航状态。

## Decisions

- 为 `useDebouncedValue` 增加可选 `resetKey`（默认 undefined，保持现有调用兼容）：内部同时保存 `{ key, value }`；key 不同时立即返回新的原始 `value` 并在 effect 内同步内部状态，不等待防抖窗口；key 相同继续沿用 250ms 防抖。
- `useSearch` 传入 `activePanelId` 作为 resetKey：切换面板立即得到该面板当前 `searchQuery`，`debouncedQuery` 与 `lastQueryByPanelRef[activePanelId]` 比较语义一致；同面板输入仍是单层 250ms 防抖。
- 不改变 `syncAll` 触发逻辑或搜索请求序号语义；切回面板仍会在数据层防抖窗口后以当前查询同步后端。

## Risks

- 低：resetKey 可选，旧调用行为不变；新增 hook 与 useSearch 回归测试覆盖，全量门禁与相关 e2e 验证。
