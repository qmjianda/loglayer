# Design

## Context

PR #83 为书签导航增加 cancelled 与文件切换保护，但同一文件同一 effect 内两次导航共享同一 listener，无序号区分；后发请求先返回后，先发请求迟到仍会覆盖。

## Decisions

- 在 hook 中维护 `navSeqRef` 递增计数；F2 handler 在 `await` 前 `const seq = ++navSeqRef.current`，返回后若 `cancelled || seq !== navSeqRef.current || targetIdx < 0` 直接 return。
- 保留 PR #83 的 cancelled 文件切换/卸载丢弃语义与原有 timeout 清理逻辑。
- 测试用两个 deferred 模拟 next/prev 乱序返回，断言旧响应不调用 setScrollToIndex/setHighlightedIndex。

## Risks

- 低风险：仅丢弃被更新导航请求取代的旧结果；单次与连续同序导航行为不变。
