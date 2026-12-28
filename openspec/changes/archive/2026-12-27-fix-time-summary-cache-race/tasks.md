# Tasks

## 1. 验收测试（先红）

- [x] 1.1 在 `crates/loglayer-local/src/host.rs` 测试模块添加 `#[cfg(test)]` 摘要构建同步门，并编写并发回归测试：q1 阻塞在摘要构建后，追加文件并 `CheckFileWatch`，放行 q1，再以新源版本执行仅覆盖追加行的 `TIME_RANGE_FILTER` 查询；运行该测试确认在旧实现下失败（可见行数为 0，未包含追加行）

## 2. 实现版本隔离

- [x] 2.1 在 `crates/loglayer-core/src/time_index.rs` 为缓存条目增加源版本 `generation`（`CachedTimeSummary` + `TimeSummaryCache`），更新 `empty_time_summary_cache`；验证 `cargo check -p loglayer-core`
- [x] 2.2 在 `crates/loglayer-local/src/host.rs` 仅复用与查询源版本一致的摘要条目，写回时不覆盖更新版本条目；验证 `cargo check -p loglayer-local`
- [x] 2.3 在 `crates/loglayer-local/src/watch.rs` 的纯追加提交流程只扩展与旧会话版本一致的摘要并标记新版本，其它条目丢弃；更新既有摘要扩展单测断言 generation，验证 `cargo test -p loglayer-local --bin loglayer time_summary` 与 1.1 回归测试通过（绿）

## 3. 回归与集成验证

- [x] 3.1 运行 `cargo test -p loglayer-core --lib time`、`cargo test -p loglayer-core --lib plan`、`cargo test -p loglayer-local --bin loglayer time` 全部通过
- [x] 3.2 运行 `cargo test --workspace` 全部通过并检查 `git diff --check`

## Workflow follow-up

- 验证通过后归档变更并同步 `openspec/specs/time-range-filtering/spec.md`。
