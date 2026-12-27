# Proposal

## Why

旧 Python `_apply_search_filter` 在搜索过滤模式（`mode="filter"`）下将 `search_matches` 收敛为 `base_visible ∩ matches`，使匹配计数、当前匹配 rank 与可见行集合一致。Rust `PlanResult::from_parts` 虽将 `visible` 设为交集，但 `matches` 仍保留全文件原始命中：

- 存在 FILTER 图层且搜索过滤模式时，被图层隐藏的搜索命中仍计入 `match_count` / `PIPELINE_FINISHED` 与搜索 rank；
- `GetSearchMatchIndex`/`GetNearestSearchRank` 按含隐藏命中的 rank 导航会返回错误行/重复视觉行，违反 `find-widget-per-panel`「匹配计数、当前匹配位置与可见行集合一致」；
- 存量 Python 验收 `test_filter_mode_composes_with_filter_layer_and_restores` 明确期望被图层隐藏的匹配集为空。

先红：新增 `plan::tests::filter_mode_matches_exclude_layer_hidden_hits`，FILTER(ERROR)+搜索 INFO(filter) 时 `plan.matches` 当前为 `[1,3,5]`（期望空集）。

## What Changes

- `PlanResult::from_parts` 在过滤模式下令 `matches = visible = base ∩ raw_matches`（共享同一 `Arc<LineBitmap>`，不额外增加位图内存/重复计算），高亮模式保持原始匹配集与 `visible = base`。
- 增量追加 `extend_plan_append` 仍基于同一 `from_parts` 得到一致收敛语义；相对时间/触达末行等既有回退路径不变。
- 新增核心测试覆盖过滤模式隐藏命中、可见命中、高亮模式保留原始匹配。

## Capabilities

### Modified Capabilities

- `find-widget-per-panel`：搜索过滤模式下匹配集 MUST 收敛到图层基础可见集与原始命中的交集，隐藏命中不计入计数/导航。

## Impact

- 核心：`crates/loglayer-core/src/plan.rs`
- 协议/前端/宿主无改动、不改版本号。
