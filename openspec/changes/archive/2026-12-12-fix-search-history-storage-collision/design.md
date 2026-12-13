# Design

## Context

生产 bundle `index-Dp7IKnRV.js` 的报错位置对应 `SearchPanel.tsx` 历史下拉中的 `item.config.regex`。`useSearchHistory` 从 `localStorage['loglayer_search_history']` 反序列化后直接 `setSearchHistory(parsed)`，没有校验条目形状。

同时 `useSearch.ts` 为“搜索历史”维护了另一套字符串数组，并使用同一个 key：

- `useSearch.setSearchQuery` 在搜索词变化时调用 `addToSearchHistory`，写入 `["ERROR", ...]`。
- `useSearchHistory` 期望 `[{ query, timestamp, config }, ...]`。

两种格式互相覆盖，下一次 `SearchPanel` 挂载并自动聚焦时，历史下拉读取字符串条目的 `config` 即崩溃。React 渲染期异常没有根级错误边界，整棵树被卸载，页面黑屏。

## Goals / Non-Goals

**Goals:**

- 修复启动后搜索历史下拉导致的整页崩溃。
- 搜索历史持久化只有一个写入格式和一个数据所有者。
- 已有用户 localStorage 中的旧字符串历史能无损迁移，不需要手动清缓存。
- 用单元/组件测试锁定旧数据兼容与 key 不再被第二写入方污染。

**Non-Goals:**

- 不改变搜索历史的 UI、条数上限或交互。
- 不新增根级 ErrorBoundary（属于独立健壮性改进，不在本次缺陷范围）。
- 不修改其他 localStorage key 或后端搜索链路。

## Decisions

### 1. 单一数据所有者：`useSearchHistory`

删除 `useSearch` 中的字符串历史实现及返回字段。全仓库确认这些字段没有消费者：`App.tsx` 只解构 `searchQuery` / `setSearchQuery` / 搜索配置等，历史下拉仅使用 `useSearchHistory`。

备选方案：

- 给 `useSearch` 换一个新 key：能消除冲突，但会留下两套历史逻辑、两套 UI 数据源，后续仍可能分叉。不采用。
- 让 `useSearch` 也读写对象格式：仍有两个写入方，职责重复。不采用。

### 2. 在读取边界做规范化与迁移

`useSearchHistory` 读取时统一走 `normalizeSearchHistory(parsed)`：

- `string` 条目 → `{ query, timestamp: Date.now(), config: 默认值 }`；
- 对象条目 → 校验 `query` 为非空字符串，`timestamp` 非法时置 0/当前时间，`config` 缺失或字段类型不对时补默认值；
- 非数组、无法解析的 JSON → 空历史，不抛错；
- 去重后若结果非空则写回，下一次读取即为稳定对象格式。

旧字符串条目的 `timestamp` 在迁移时取当前时间，避免 UI 显示 1970 年。

备选方案：

- 只在 `SearchPanel` 里用 `item.config?.regex` 防御：能避免本次崩溃，但脏数据会一直留在存储中，其他读取方仍会踩坑；且掩盖格式冲突，不采用。
- 版本化 key（`_v2`）并丢弃旧历史：简单但损失用户历史，不采用。

### 3. 测试分层

- `useSearchHistory.test.ts`：字符串数组迁移、缺失 config 补齐、畸形 JSON 容错、合法对象保持。
- `SearchPanel.test.tsx`：预置字符串历史后渲染并聚焦，历史项正常展示、无未捕获异常。
- `useSearch.test.ts`：搜索提交后 localStorage 中仍是对象格式（由 `useSearchHistory` 写入的数据不被覆盖）。

## Risks / Trade-offs

- [旧字符串条目迁移后时间显示为迁移时间] → 这些条目本来就没有时间信息，用迁移时间比 1970 更自然。
- [非数组数据被静默丢弃] → localStorage 是外部输入，容错优先；丢弃损坏数据比整页崩溃可接受。
- [删除 `useSearch` 历史字段可能影响未发现的调用方] → TypeScript 编译会暴露所有引用；当前全仓库已确认无消费者。

## Migration Plan

无需用户操作。首次加载时自动将旧字符串历史转换为对象格式并写回。`loglayer_search_history` key 保持原名。

## Open Questions

无。
