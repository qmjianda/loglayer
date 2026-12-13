# Proposal

## Why

重启应用后打开搜索视图会直接黑屏，控制台报：

```
Uncaught TypeError: Cannot read properties of undefined (reading 'regex')
    at Array.map (...)
```

根因是搜索历史存在两个互不兼容的写入方，共用同一个 localStorage key `loglayer_search_history`：

- `hooks/useSearch.ts` 把历史写成 `string[]`（`["ERROR", "WARN"]`）。
- `hooks/useSearchHistory.ts` 把历史写成 `{ query, timestamp, config }[]`。

`SearchPanel` 挂载时自动聚焦搜索框并展开历史下拉，随后读取 `item.config.regex`。当 key 中存的是 `useSearch` 写入的字符串数组时，`item.config` 为 `undefined`，渲染期抛错且没有根级 ErrorBoundary 兜底，整个 React 树被卸载，表现为黑屏。

## What Changes

- 搜索历史只保留一个数据所有者：`useSearchHistory` 的对象格式；删除 `useSearch` 中已无消费者的字符串历史读写（其 `searchHistory` / `clearSearchHistory` / `removeFromSearchHistory` 均未被任何组件使用）。
- `useSearchHistory` 读取 localStorage 时做边界校验与迁移：旧版字符串条目转换为带默认 `config` 的对象，缺失 `config` 的条目补齐默认值，非数组/畸形 JSON 回退为空历史而不是抛错；迁移结果写回，后续加载格式稳定。
- 增加回归测试：hook 层覆盖字符串数组、缺失 config、畸形 JSON 与合法对象四种输入；`SearchPanel` 层覆盖“带旧版字符串历史启动并聚焦”不再崩溃；`useSearch` 层确认搜索提交不再改写该 key。

## Capabilities

### New Capabilities

- `search-history`: 搜索历史的持久化格式单一、读取容错，旧数据可自动迁移。

### Modified Capabilities

无。

## Impact

- 前端：`frontend/src/hooks/useSearch.ts`、`frontend/src/hooks/useSearchHistory.ts`。
- 测试：新增 `frontend/src/hooks/useSearchHistory.test.ts`，扩展 `frontend/src/components/SearchPanel.test.tsx`、`frontend/src/hooks/useSearch.test.ts`。
- 后端 API、数据格式与依赖均无变化。
