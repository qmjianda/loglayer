# Design

## Context

`fetchBookmarks` 原先只处理 `activeFileId==null` 清空，以及缓存命中时 set 缓存值；未命中分支直接保持旧 state 直到网络返回。PR #59 修复了请求乱序，但遗漏了“无缓存切换”的展示隔离。

## Decisions

- 未命中缓存分支立即 `setBookmarks({})`/`setPreviews({})`；请求返回后仍经 `isCurrent()` 校验再写入，保持乱序丢弃语义。
- 不改变缓存分享与后台刷新策略（命中缓存仍先展示旧缓存再刷新）。
- 回归测试使用 deferred 控制 B 请求，断言挂起期间状态为空且预览为空，返回后为 B 数据。

## Risks

- 低风险：仅在未缓存文件加载期间展示空书签直到响应到达，避免错误显示其他文件书签。
