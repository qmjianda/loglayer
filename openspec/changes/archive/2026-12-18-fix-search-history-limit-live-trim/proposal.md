# Proposal

## Why

PR #78 修复了搜索历史上限在“加载”与“下一次新增”时生效，但用户在设置面板内修改 `searchHistoryLimit` 时，若不再提交新搜索，已打开的历史下拉仍显示超过新上限的条目，直到下一次搜索才截断，设置展示不一致。

## What Changes

- `useSearchHistory` 每次渲染读取 `getHistoryLimit()`，并在上限变化时立即截断当前 `searchHistory` 并写回存储（未超限时保持原引用）。
- 新增回归测试：初始 8 条上限 50 → 会话内改为 3 并重渲染后立即剩 3 条且存储同步。
- 同步 OpenSpec `search-history`。

## Capabilities

### Modified Capabilities

- `search-history`：补充会话内修改上限即时截断契约。

## Impact

- 前端：`frontend/src/hooks/useSearchHistory.ts`、`useSearchHistory.test.ts`。
