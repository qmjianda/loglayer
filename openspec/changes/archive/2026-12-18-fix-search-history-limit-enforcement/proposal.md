# Proposal

## Why

`useSearchHistory` 对“搜索历史记录数”设置（`settings.searchHistoryLimit`）执行不一致：

- 加载历史时不按上限截断：存储中已有 50 条、设置上限改为 10 后刷新，下拉仍显示 50 条；
- `limitRef` 仅在 `searchHistory` 变化后的 effect 中更新：用户在设置面板修改上限后，下一次新增仍按旧上限截断（先红测试收到 21 条而非 5 条）。

## What Changes

- 加载阶段按 `getHistoryLimit()` 截断规范化后的历史并写回存储（空则移除 key）。
- 移除 `limitRef`，`addToHistory` 每次新增实时读取 `getHistoryLimit()`，设置修改立即生效。
- 新增加载截断与设置变更后新增的回归测试。

## Capabilities

### Modified Capabilities

- `search-history`：补充历史记录数上限在加载与新增时的强制执行契约。

## Impact

- 前端：`frontend/src/hooks/useSearchHistory.ts`、`useSearchHistory.test.ts`。
