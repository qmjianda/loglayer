# Design

## Context

参见 `proposal.md` 的 Why。当前实现约束：

- `TimeSummaryCache` 是 `Arc<Mutex<BTreeMap<String, Arc<Vec<BlockTimeSummary>>>>>`，挂在 `Session.time_summaries`，键仅按归一化格式（`auto`/`iso`/`standard`/`unix`）。
- `spawn_plan_job` 开始时克隆该 `Arc`，缺失格式时在阻塞线程基于旧源快照构建摘要并直接写回共享 map；之后计划提交才受 generation/job_seq 栅栏保护。
- watch 纯追加提交在同一 `Arc` 上原地扩展摘要；提交栅栏不要求在途查询结束。
- 因此旧查询可以在 watch 提交后写回旧源版本的摘要条目，污染新版本缓存；后续查询可能据此跳过包含新增行的块。

## Goals / Non-Goals

**Goals:**

- 摘要缓存条目与源版本绑定，查询只读取当前源版本条目，写回不得覆盖更新版本条目。
- 保持现有性能路径（首次构建、跨查询复用、append 增量扩展）与非摘要路径不变。
- 用确定性并发回归测试覆盖“在途摘要构建 + watch 纯追加提交”交错。

**Non-Goals:**

- 不改变时间解析/过滤语义、前端校验或 RPC 协议。
- 不引入持久化索引或多进程共享摘要。
- 不处理 watch 提交与在途查询提交之间的其它并发一致性（如快照图层与最新图层不一致），另案评估。
- 不优化同版本重复构建同一格式摘要的并发去重（现有行为，结果幂等）。

## Decisions

### D1：缓存条目携带源版本 `generation`

在 `loglayer-core::time_index` 增加缓存条目类型：

```rust
pub struct CachedTimeSummary {
    pub generation: u64,
    pub blocks: Arc<Vec<BlockTimeSummary>>,
}
pub type TimeSummaryCache = Arc<Mutex<BTreeMap<String, CachedTimeSummary>>>;
```

`TimeSummaryMap`（单次查询传给 `compute_plan` 的 map）保持格式 → 摘要不变，避免扩散到核心计算 API。

考虑过的替代方案：

1. **只在 `CommitPlan` 通过栅栏后写入摘要**：需要把构建结果随 `HostMsg::CommitPlan` 传递，并处理计划缓存命中/失败分支，改动面更大；且 watch 与查询的提交顺序仍需额外协调。可作为后续更彻底的“单写者缓存”重构。
2. **map key 改为 `(generation, format)`**：旧版本条目天然不会被新版本查到，但每次竞态都会累积旧条目，需要额外清理策略。
3. **watch 提交时取消在途查询任务**：不改变已完成的摘要构建；且会增加查询取消/重试路径复杂度。

选择条目内携带 generation：改动局部、无界增长可控（每个格式最多保留一个条目，后续查询覆盖）。

### D2：查询读取与写回按版本过滤/防覆盖

- 查询读取：仅当 `entry.generation == source_for_job.generation` 时复用 `entry.blocks`；否则忽略并重新构建。
- 查询写回：仅当 map 中不存在该格式条目，或已有条目 `generation <= 构建所用源版本` 时写入；更新版本条目不可被旧任务覆盖。

### D3：watch 纯追加只扩展旧会话版本的条目

`try_commit_refresh` 在替换 `session.source` 前记录 `old_generation`：

- 纯追加（`append && !touched_last_line`）：只扩展 `entry.generation == old_generation` 的条目，扩展结果标记为新源版本；其它条目丢弃。
- 非纯追加（replace/rewrite/truncate/补全末行）：沿用现有策略清空缓存。
- 编码切换与 `ClearCache` 仍重置缓存 `Arc`，旧任务只写入已分离的旧 map，不受影响。

### D4：确定性并发回归测试

在 query 任务构建摘要完成、写回缓存之前提供 `#[cfg(test)]` 一次性同步门：

1. 打开小文件（含旧时间戳行），启动时间范围过滤查询 q1，q1 在构建摘要后被门阻塞。
2. 追加一条落在查询范围内的时间戳行，执行 `CheckFileWatch` 并确认刷新成功。
3. 放行 q1；q1 的旧计划提交因源版本变化失败。
4. 对新源版本执行时间过滤查询 q2（查询范围仅覆盖追加行），断言可见行数为 1（含追加行）。

在未修复实现下，q1 的旧摘要污染共享缓存，q2 误判块不可能命中而返回 0（红）；修复后 q2 忽略旧版本条目并重建摘要，返回 1（绿）。

## Risks / Trade-offs

- **旧版本条目在 watch 提交后短暂残留** → 查询读取时按 generation 过滤，下一次构建即覆盖；每格式至多一个陈旧条目，内存有界。
- **测试同步门为全局静态** → 仅 `cfg(test)` 编译、一次性消费；测试安装后确保在异常路径也能恢复（超时依靠测试运行器，避免持锁阻塞其它测试）。
- **相关竞态未覆盖**（watch 提交与在途查询图层/搜索提交顺序）→ 本变更明确不引入/扩大该问题，建议后续独立变更补栅栏校验。

## Migration Plan

无持久化数据与对外协议变化；回滚仅需还原代码。测试门仅在测试构建存在。
