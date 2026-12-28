# Design

## 根因

源基线栅栏按命令增量接入：内容读取、计划计算、书签锚点与文件快照逐步接入，但纯坐标/rank 与折叠显示命令被误判为“无内容字节即可放行”。这些命令的结果仍由旧 `SourceFile` 行索引、旧 `PlanResult` 位图与旧 `DisplayState` 折叠区间推导，外部替换/原地改写后会与当前磁盘版本不一致。

## 方案

- 在所有相关读路径（`execute_read`）与 actor 变更路径（`dispatch_mutation`）中，位于访问会话字段之前统一调用 `ensure_source_baseline_for_read(&mut session, &file_id)?`（actor 路径按既有模式 `reply.send(Err(error.with_request_id(&request_id)))` 并 return）。
- 覆盖命令：
  - 搜索 rank/范围：`GetSearchMatchIndex`、`GetSearchMatchPhysical`、`GetNearestSearchRank`、`GetNearestSearchRankAtPhysical`、`GetSearchMatchesRange`
  - 坐标映射：`PhysicalToVisualIndex`、`VisualToPhysicalIndex`
  - 折叠显示：`RevealPhysicalLine`、`SetHiddenRunExpanded`、`CollapseAllHiddenRuns`
- 缺失会话行为保持不变（读路径仍返回 `-1`/原坐标/空列表；actor 路径仍返回 `not_found`）。
- 共享栅栏内部已有元数据 O(1) 快速路径与安全追加缓存，不新增采样热路径；`ClearBookmarks` 清除全部书签不依赖行号/锚点解析，显式保持放行。
- 刷新后 `CheckFileWatch` 重建 `result` 与 `effective_matches` 并重置折叠显示，坐标命令自动恢复。

## 备选与取舍

- 不在 `bridge_client` 逐个命令扩展错误处理：现有 catch 已返回安全空值/`-1`，并可能打印非静默错误；与热路径内容读取的 `stale` 静默重试策略一致。
- 不禁止安全追加：与既有热路径一致，纯追加前缀未变时旧坐标映射仍成立。
