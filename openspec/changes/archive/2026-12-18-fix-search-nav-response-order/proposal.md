# Proposal

## Why

`useSearch` 的搜索导航（F3/Shift+F3 的 `findNextSearchMatch`、结果跳转 `jumpToRank`）已做跨文件/面板隔离（PR #84），但仍缺少请求序号与搜索上下文校验：

- 快速连续触发搜索导航时，旧请求迟到会覆盖最新导航结果；
- 等待期间用户修改搜索词或搜索配置（regex/大小写/整词/模式），旧查询的匹配索引仍会写入当前面板并返回给调用方，导致跳转到新查询的错误行。

## What Changes

- `useSearch` 增加 `searchNavSeqRef` 请求序号与 `searchQueryRef`/`searchConfigKeyRef` 最新上下文引用；导航请求 await 返回后若序号非最新、查询/配置变化或组件卸载，则返回 -1 且不写 store。
- 同时覆盖 `findNextSearchMatch` 与 `jumpToRank`。
- 新增 2 个 deferred 回归测试：连续导航乱序仅应用最新、等待期间修改查询丢弃旧结果；同步 OpenSpec `async-navigation-isolation`。

## Capabilities

### Modified Capabilities

- `async-navigation-isolation`：补充搜索导航请求乱序与搜索条件变化丢弃契约。

## Impact

- 前端：`frontend/src/hooks/useSearch.ts`、`useSearch.test.ts`。
