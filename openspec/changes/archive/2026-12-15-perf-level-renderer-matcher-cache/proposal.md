# Proposal

## Why

LEVEL 渲染器对每个可见行、每个日志级别都重新 `new RegExp('\\b'+level+'\\b','gi')` 并调用 `matchAll`（内部还会克隆正则）。默认 6 个级别意味着每行 6 次编译 + 6 次克隆，属于渲染热路径的固定开销；级别过滤/快速级别过滤是高频路径，滚动新行时开销持续。

## What Changes

- 新增 `getLevelMatcher(level)`：有界缓存（上限 64，超出淘汰最早）编译字面量转义后的 `\b<level>\b` 大小写不敏感全局正则，跨可见行复用。
- LEVEL 渲染器改为缓存正则的 `exec` 循环（每次重置 `lastIndex`）避免 `matchAll` 克隆；非数组 `levels` 安全回退默认级别，非字符串/空级别条目跳过。
- 修正共享 `matchedSpan` 的整词跨度计算（HIGHLIGHT wholeWord 中段匹配不再包含前导空白字符），LEVEL 改用直接匹配区间。
- 保持默认配色、整词匹配、大小写不敏感与自定义 `levels` 语义不变；新增缓存复用/偏移测试，并用 100k 行基准记录优化前后耗时（约 188.7~227.8ms → 74.3~76.1ms，约 2.6~3x）。

## Capabilities

### New Capabilities

- `level-renderer-caching`: LEVEL 渲染器跨行复用编译后的级别匹配正则，并保证整词区间精确。

### Modified Capabilities

（无）

## Impact

- 前端：`frontend/src/rendering/registry.ts`、`frontend/src/rendering/registry.test.ts`
- 无后端/持久化/配置格式变更
