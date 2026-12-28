# Proposal

## Why

时间摘要缓存挂在会话级共享 `Arc` 上：查询任务在旧源版本构建摘要后直接写回，而 watch 追加提交会在同一 `Arc` 上原地扩展摘要并推进源版本。两者并发时，旧版本摘要可能在 watch 提交后写入并污染新版本缓存，使后续查询把包含新增行的时间块误判为不可能命中而漏掉追加行。规格已要求文件变化后不得返回陈旧索引结果，但缺少并发在途任务的版本隔离保证。

## What Changes

- 时间摘要缓存条目携带其所属源版本 `generation`：查询仅复用与当前源版本一致的条目，写回时不得覆盖更新版本的条目。
- watch 纯追加提交只扩展与旧会话版本匹配的摘要条目并标记为新版本；非纯追加、清缓存与编码切换继续清空缓存。
- 新增确定性并发回归测试：在摘要构建完成但尚未写回的同步点暂停查询任务，触发 watch 追加提交后再放行，验证新版本查询仍能看到追加的范围内行。
- 更新 `time-range-filtering` 规格，补充并发在途摘要构建的源版本隔离要求与场景。

## Capabilities

### New Capabilities

（无）

### Modified Capabilities

- `time-range-filtering`: 时间索引构建与复用、增量追加后结果正确；补充“在途摘要构建不得污染新源版本缓存”的并发隔离要求与验收场景。

## Impact

- 核心：`crates/loglayer-core/src/time_index.rs` — `TimeSummaryCache` 条目增加源版本 `generation`。
- 宿主：`crates/loglayer-local/src/host.rs`（摘要读取/写回按版本过滤与防覆盖）、`crates/loglayer-local/src/watch.rs`（append 扩展校验旧版本并标记新版本，更新既有单测）。
- 状态/测试：`Session.time_summaries` 类型引用、`watch.rs` 摘要缓存单测、`host.rs` 并发回归测试。
- 对外 API / RPC / 前端无变化；归档时同步 `openspec/specs/time-range-filtering/spec.md`。
