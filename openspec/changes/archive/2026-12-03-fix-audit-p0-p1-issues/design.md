# Design

## 背景

审计确认的问题集中在三条数据路径：搜索参数/输入 → rg；watch 追加 → 分析/统计；搜索结果列表 → 预览读取。修复原则是先恢复正确性，再用增量与批量接口消除性能放大。

## 决策

### 1. 搜索正确性

- `compute_search_matches` 统一构造 rg 参数：所有 flag 先追加，最后 `["-e", query]` 或 `["-F", query]`。
- rg 返回码非 0/1 时抛出 `OSError`，由 `PipelineWorker` 的 error 通道上报；不再静默空结果。
- 移除 SearchPanel 对普通输入的隐式 SQL 转换；字面查询按原文发送。SQL 语法若未来需要，应作为显式模式新增，不在本次自动生效。
- SearchPanel 显示 `currentMatchNumber`（已 1 基），无当前匹配显示 `0/N`。
- `findNextSearchMatch` 在 `currentMatchRank === -1` 时允许直接请求 rank 0，不再依赖可能过期的 `searchMatchCount`；搜索完成后统一定位首条/最近匹配。

### 2. per-tab 同步

SearchPanel 增加 `externalQuery → inputValue` 同步（带 syncing 标记避免回写），提交 effect 只依赖 `inputValue`，通过 ref 调用最新 `onSearch`。这样切换 tab 时显示目标 tab 的词，且不会用旧输入覆盖目标 tab。

### 3. 搜索结果批量页

新增 `get_search_results_page(file_id, start_rank, count)`：
- 从 `session.search_matches` 取一页 physical 行；
- 精确判断是否在 `visible_indices` 中；
- 可见行读取 processed content（复用 `_read_processed_lines`），隐藏行标记 `hidden` 并读取原始内容用于展示；
- 返回 `{rank, visualIndex, content, hidden}`。
前端 `SearchResultsPanel` 单次调用该接口，去掉逐行 `physicalToVisualIndex` 与 `minV..maxV` 大区间读取。隐藏行展示“被过滤隐藏”，点击不跳转。

### 4. watch 增量

- `BoundedInput` 增加 `start`，从旧 EOF 开始喂给 rg。
- `PipelineWorker` 增加 `line_base`，把分片 rg 的相对行号平移到全局 physical index；搜索匹配同样加 base。
- `_refresh_watched_file` 在 `append` 且 `!touched_last_line` 且 `!analysis_changed` 时：
  - 无处理层：直接算新增搜索匹配（若有），可见行仍为全量；
  - 有处理层：对新增片段跑 PipelineWorker，合并新增 visible/matches；
  - 合并后调用 `_apply_search_filter`；
  - 任何不满足条件（截断/替换/重写/配置变化/partial line）回退全量。
- 统计：`_scan_log_level_stats` 改为流式读取；新增 `_update_log_level_stats_append`，基于 `_stats_latest[realpath]` 加新增行计数，并写入新 size/mtime 缓存键。App 仍按 commit 请求 stats，但会命中增量缓存。
- 刷新进行中合并请求沿用现有 `watch_dirty`/`watch_task` 单任务模型。

### 5. 其它

- 导出：`_read_line_data` 改用 `session.read_bytes`，watch 模式可用。
- 空状态：totalLines=0 且非搜索中显示“没有可见的日志行”；activeFileId 变化清空 highlightedIndex。
- 自动换行：虚拟滚动固定行高与多行内容冲突，本次禁用设置项并保持单行渲染，避免重叠；完整可变行高留待独立变更。
- 路径：`basename` 去尾部斜杠；后端目录遍历跳过 `.loglayer`。
- 工作区搜索：AbortController + loading guard；结果点击先 physical→visual。
- 分屏：增加 `onDidActiveGroupChange` 同步 `api.activePanel`。

## 风险

- 增量 watch 对“追加片段处理层状态”的假设：现有内置过滤层按行独立；若未来有跨行状态层，需要回退全量。以 `touched_last_line` 和 `analysis_changed` 作为安全边界，并保留全量路径。
- 统计增量依赖 `_stats_latest` 已存在；首次统计仍全量。通过 LRU/清空接口同步清理。
- 禁用自动换行是行为回退，但消除错误显示；在设置 UI 中明确说明。

## 测试策略

- 后端单测：regex 四种组合、rg 错误上报、stats 增量与流式、导出 watch、search results page 稀疏/隐藏、路径过滤。
- 后端集成：append 增量在 filter/search 组合下与全量结果一致；截断/替换回退。
- 前端单测：SearchPanel tab 同步/字面查询、计数、useSearch rank 0 定位、bridge client 批量页。
- E2E（如稳定）：watch 追加后导出、空文件状态、分屏切 group 搜索归属。
