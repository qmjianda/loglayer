# Design

## Context

文件级统计当前位于 `FileBridge`：`_stats_cache/_stats_latest/_stats_inflight/_stats_cache_lock/_stats_generation` 与扫描、追加合并、失效、诊断耦合在 2000 行类中。`StatsWorker` 通过类名字符串区分过滤层与渲染层，插件子类无法命中。

## Decisions

1. **服务边界**
   - `LevelStatsService` 只负责“文件路径 → 级别计数”的缓存与并发，不感知会话/文件 ID。
   - 扫描函数由构造参数注入；`FileBridge` 传入 `lambda path: self._scan_log_level_stats(path)`，保留测试对 `FileBridge._scan_log_level_stats` 的 monkeypatch 语义。
   - `snapshot()` 返回 `{hit, miss, entries}`，供 `/api/diagnostics` 使用。

2. **FileBridge 兼容层**
   - `_calculate_log_level_stats` / `invalidate_stats` / `update_log_level_stats_append` / `_clear_stats_cache` 保持原签名，内部委托服务。
   - `_stats_cache` 与 `_stats_cache_limit` 以属性暴露，现有 14 例统计测试不改。

3. **图层能力**
   - `Component.stats_query()` 默认从 `query/regex/caseSensitive/wholeWord` 生成统计条件；无 query 返回 `None`。
   - `LevelLayer.stats_query()` 覆盖为 `\b(LEVEL1|LEVEL2)\b` 正则。
   - `StatsWorker` 判定父过滤条件：`category == LayerCategory.FILTERING` 且 `enabled` 且 `stats_query()` 非空。
   - 无 `stats_query` 的旧对象走 duck-typing 兼容（`levels`/`query` + `type in (FILTER, LEVEL)`），不读取类名。

4. **行为保持**
   - 缓存键仍为 `(realpath, size, mtime_ns)`；LRU 上限 64；同键并发只扫描一次；generation 防止失效后回写；append 只在 latest 大小匹配时合并。
   - 渲染层（HIGHLIGHT/ROWTINT）有 query 时仍产生自身统计，但不作为父过滤条件。

## Test Strategy

- 新增 `tests/unit/test_level_stats_service.py`：
  - 改名后的 `NativeFilterLayer` 子类可作为父过滤条件并计数；
  - 改名后的 `LevelLayer` 子类按等级正则计数；
  - 无 `stats_query` 的旧式图层仍可统计；
  - `invalidate` 后 append 不复活旧统计。
- 现有 `test_log_level_stats.py`（14 例）、`test_stats_incremental_watch.py`、`test_stats_worker.py` 作为回归。
- `ruff check` + `pytest` 全量 + e2e 58 例。

## Risks / Trade-offs

- 服务通过回调调用 FileBridge 扫描方法，存在一层间接调用；换来测试兼容与关注点分离。
- 旧式图层兼容路径保留 duck-typing，属于过渡代码；新插件应实现 `stats_query()`。
