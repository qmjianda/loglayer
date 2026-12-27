# Proposal

## Why

`search-results-ux` 要求同一文件同一查询的搜索配置（正则/大小写/全字/模式）变化或匹配总数收缩时清空旧结果状态，不得保留旧 rank 导致计数大于匹配数或点击错行；`per-tab-search` 要求匹配计数、当前匹配位置与结果一致。

当前前端存在两处陈旧 rank：

1. `useSearchStore.setConfig` 只合并 `config`，不重置 `currentMatchRank/currentMatchIndex`；`useSearch` 仅在查询词变化（`markQueryDispatched` 为 true）时重置 rank。同一查询词切换大小写/全字/正则/模式时，管线按新配置重算并更新 `searchMatchCount`（例如 100→10），但 rank 仍为 90，Find Widget 与侧栏显示 `91 / 10` 且 `currentMatchIndex` 指向已不匹配的旧行。
2. 匹配总数收缩（文件监视更新/过滤变化导致 `searchMatchCount` 下降）时未校验当前 rank 是否越界，即使没有改配置也会保留旧 rank。

先红：新增 `searchStore.test.ts` 用例（`setConfig` 后 rank 仍 90 期望 -1）与 `useSearch.test.ts` 用例（同一查询切换大小写后 rank 仍 90、匹配总数从 100 收缩到 10 后 rank 仍 90，均期望 -1）。

## What Changes

- `useSearchStore.setConfig` 比较合并后配置的 `regex/caseSensitive/wholeWord/mode` 是否实际变化；变化时重置该面板 `currentMatchRank/currentMatchIndex` 为 -1（相同值 patch 不重置，其他面板不受影响）。
- `useSearch` 增加匹配总数收缩保护：同一文件/面板上下文内 `searchMatchCount` 变化后，若匹配数变为 0 或当前 rank >= 匹配数，则重置当前匹配为 -1；切换文件/面板（上下文变化）时不清理各面板保留状态。
- 新增 store 与 hook 测试覆盖配置实际变化重置、相同 patch 保留、模式变化重置、跨面板隔离、同查询切配置同步并使用新配置、匹配总数收缩越界重置。

## Capabilities

### Modified Capabilities

- `search-results-ux`：搜索配置实际变化或匹配总数收缩时当前匹配 rank/index 必须重置，不得显示越界计数或保留陈旧匹配。

## Impact

- 前端：`frontend/src/store/searchStore.ts`、`frontend/src/hooks/useSearch.ts` 及对应测试
- 无协议/Rust 变化、不改版本号。
